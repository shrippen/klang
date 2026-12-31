#include "vulkan_item.h"

#include <QtGui/QScreen>
#include <QtGui/QVulkanInstance>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/qsgtexture_platform.h>

#include <memory>

extern "C" {
void klang_stage_forget(uint64_t device);
}

namespace {
// Of a window: the device its engines are on.
constexpr char DeviceProperty[] = "klangDevice";

// Holds an item's picture: the engine keeps its picture and shadow buffers only while one
// of these exists. It goes with its item, on the render thread.
class PictureNode : public QSGSimpleTextureNode
{
public:
    PictureNode(EngineHold engine, uint64_t device, uint64_t item)
        : m_engine(engine), m_device(device), m_item(item)
    {
        setFiltering(QSGTexture::Linear);
        m_engine.claim();
    }

    ~PictureNode() override
    {
        // Qt's hold on the image goes before the image does.
        m_texture.reset();
        m_engine.release(m_device, m_item);
    }

    // Shows `next` and drops the one before.
    void show(QSGTexture *next)
    {
        setTexture(next);
        m_texture.reset(next);
    }

private:
    const EngineHold m_engine;
    const uint64_t m_device, m_item;
    std::unique_ptr<QSGTexture> m_texture;
};
} // namespace

VulkanItem::VulkanItem(EngineHold engine, QQuickItem *parent) : QQuickItem(parent), m_engine(engine)
{
    setFlag(ItemHasContents);
    m_timer.setSingleShot(true);
    m_timer.setTimerType(Qt::PreciseTimer);
    connect(&m_timer, &QTimer::timeout, this, &QQuickItem::update);
    // Another rate holds at once.
    connect(this, &VulkanItem::rateChanged, this, [this] {
        m_due = QDeadlineTimer(0);
        update();
    });
    connect(this, &QQuickItem::visibleChanged, this, &VulkanItem::look);
    connect(this, &QQuickItem::windowChanged, this, &VulkanItem::meet);
}

// What QQuickItem still says while it goes must not reach `rest`: the subclass is gone.
VulkanItem::~VulkanItem()
{
    disconnect(this, &QQuickItem::visibleChanged, this, nullptr);
    disconnect(this, &QQuickItem::windowChanged, this, nullptr);
}

void VulkanItem::meet(QQuickWindow *window)
{
    if (!window) {
        look();
        return;
    }
    connect(window, &QQuickWindow::frameSwapped, this, &VulkanItem::next);
    connect(window, &QWindow::visibilityChanged, this, &VulkanItem::look);
    window->installEventFilter(this);
    // The engines live on Qt's device: they go before the device does, item or not. Once a
    // window, however often a mode opens.
    if (!window->property("klangStage").toBool()) {
        const auto forget = [window] { klang_stage_forget(window->property(DeviceProperty).toULongLong()); };
        connect(window, &QQuickWindow::sceneGraphInvalidated, window, forget, Qt::DirectConnection);
        window->setProperty("klangStage", true);
    }
    // the window may be shown already
    look();
}

// Covered counts where the system says so: under Wayland a covered window gets no more frame
// callbacks, and Qt then calls it unexposed.
bool VulkanItem::seen() const
{
    const QQuickWindow *shown = window();
    return isVisible() && shown && shown->isExposed() && shown->visibility() != QWindow::Hidden
        && shown->visibility() != QWindow::Minimized;
}

// Something changed who sees it: rest, or draw a fresh picture at once.
void VulkanItem::look()
{
    const bool exposed = seen();
    if (!exposed) {
        rest();
    }
    if (exposed != m_exposed) {
        m_exposed = exposed;
        Q_EMIT exposedChanged();
    }
    update();
}

bool VulkanItem::eventFilter(QObject *, QEvent *event)
{
    if (event->type() == QEvent::Expose) {
        look();
    }
    return false;
}

// The frame is out: the next one, if something moves and somebody can see it.
void VulkanItem::next()
{
    if (m_moving && seen()) {
        m_timer.start(int(m_due.remainingTime()));
    }
}

// While a picture is on its way, the window is not asked for one of its own: it would be
// composed anew to show what it shows.
void VulkanItem::wake()
{
    if (!m_moving || m_due.hasExpired()) {
        update();
    }
}

void VulkanItem::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    update();
}

// From the render thread: QML hears of it on its own.
void VulkanItem::report(bool ready, bool failed)
{
    if (ready == m_ready && failed == m_failed && !m_news) {
        return;
    }
    m_ready = ready;
    m_failed = failed;
    m_news = false;
    QMetaObject::invokeMethod(this, &VulkanItem::stateChanged, Qt::QueuedConnection);
}

QSGNode *VulkanItem::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    const QSize size = (boundingRect().size() * window()->effectiveDevicePixelRatio()).toSize();
    auto *ri = window()->rendererInterface();
    if (size.isEmpty() || ri->graphicsApi() != QSGRendererInterface::Vulkan) {
        delete old;
        blank();
        report(false, !size.isEmpty());
        return nullptr;
    }

    using RI = QSGRendererInterface;
    auto *instance = static_cast<QVulkanInstance *>(ri->getResource(window(), RI::VulkanInstanceResource));
    const QVersionNumber api = instance->apiVersion();
    const auto resource = [&](RI::Resource which) { return ri->getResource(window(), which); };
    const Device device{ reinterpret_cast<uint64_t>(instance->vkInstance()),
                         reinterpret_cast<uint64_t>(*static_cast<VkPhysicalDevice *>(resource(RI::PhysicalDeviceResource))),
                         reinterpret_cast<uint64_t>(*static_cast<VkDevice *>(resource(RI::DeviceResource))),
                         VK_MAKE_API_VERSION(0, api.majorVersion(), api.minorVersion(), 0),
                         *static_cast<uint32_t *>(resource(RI::GraphicsQueueFamilyIndexResource)),
                         *static_cast<uint32_t *>(resource(RI::GraphicsQueueIndexResource)) };

    window()->setProperty(DeviceProperty, qulonglong(device.device));
    // The music may go on telling: unseen, the last picture stays.
    if (!seen()) {
        return old;
    }
    const Drawn drawn = draw(device, size, float(window()->screen()->refreshRate()));
    m_moving = drawn.moving;
    m_due = QDeadlineTimer(int(drawn.waitMs), Qt::PreciseTimer);
    m_frames = int(drawn.frames);
    report(drawn.image != 0, drawn.failed);
    if (!drawn.image) {
        delete old;
        return nullptr;
    }

    auto *node = static_cast<PictureNode *>(old);
    if (!node) {
        node = new PictureNode(m_engine, device.device, reinterpret_cast<uint64_t>(this));
    }
    const auto image = reinterpret_cast<VkImage>(drawn.image);
    auto *shown = node->texture();
    const auto *native = shown ? shown->nativeInterface<QNativeInterface::QSGVulkanTexture>() : nullptr;
    // The same image as last time holds the new picture: nothing to hand over.
    if (!native || native->nativeImage() != image || shown->textureSize() != size) {
        node->show(QNativeInterface::QSGVulkanTexture::fromNative(
            image, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, window(), size));
    }
    node->setRect(boundingRect());
    node->markDirty(QSGNode::DirtyMaterial);
    return node;
}
