#include "stage.h"

#include <QtCore/QThreadPool>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QImage>
#include <QtGui/QPainter>
#include <QtGui/QScreen>
#include <QtGui/QVulkanInstance>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/qsgtexture_platform.h>

#include <memory>

namespace {
// The same layouts as in stage.rs.
struct Device { uint64_t instance, card, device; uint32_t api, family, queue; };
struct Utf8 { const char *data; size_t len; };
struct Told { Utf8 stops, line, spectrum; float level, low, mid, high, leanX, leanY; int32_t beats; bool running, motion; };
struct Sounded { Utf8 spectrum; float level, low, mid, high; };
struct Drawn { uint64_t image; int32_t world; uint32_t waitMs, frames; bool moving, failed; };

// A sign is 4.4 by 0.86 m; its picture, its red foot and the title's sizes in pixels.
constexpr int SignWidth = 1024, SignHeight = 200, SignFoot = 24, SignMargin = 32;
constexpr int LargeTitle = 104, SmallTitle = 64, TitleStep = 4;
constexpr int CoverSide = 512;
} // namespace

extern "C" {
Journey *klang_journey_new();
void klang_journey_free(Journey *);
void klang_journey_tell(Journey *, const Told *);
void klang_journey_sound(Journey *, const Sounded *);
void klang_journey_rest(Journey *);
Order *klang_journey_sign(Journey *, Utf8 *title);
Order *klang_journey_cover(Journey *);
void klang_order_fill(Order *, uint32_t width, uint32_t height, const uint8_t *);
Drawn klang_journey_draw(Journey *, const Device *, uint32_t width, uint32_t height, float refresh);
void klang_stage_claim();
void klang_stage_release();
void klang_stage_forget();
}

namespace {
// Hands an RGBA8888 picture in; on any thread.
void fill(Order *order, const QImage &picture)
{
    klang_order_fill(order, picture.width(), picture.height(), picture.constBits());
}

// Holds the ride's picture: the engine keeps its picture and shadow buffers only while one
// of these exists. It goes with its item, on the render thread.
class RideNode : public QSGSimpleTextureNode
{
public:
    RideNode()
    {
        setFiltering(QSGTexture::Linear);
        klang_stage_claim();
    }

    ~RideNode() override
    {
        // Qt's hold on the image goes before the image does.
        m_texture.reset();
        klang_stage_release();
    }

    // Shows `next` and drops the one before.
    void show(QSGTexture *next)
    {
        setTexture(next);
        m_texture.reset(next);
    }

private:
    std::unique_ptr<QSGTexture> m_texture;
};
} // namespace

TrainRide::TrainRide(QQuickItem *parent) : QQuickItem(parent), m_journey(klang_journey_new())
{
    setFlag(ItemHasContents);
    connect(this, &TrainRide::changed, this, &QQuickItem::update);
    connect(this, &TrainRide::sounded, this, &TrainRide::hear);
    connect(this, &QQuickItem::visibleChanged, this, &TrainRide::look);
    connect(this, &QQuickItem::windowChanged, this, &TrainRide::meet);
}

TrainRide::~TrainRide() { klang_journey_free(m_journey); }

void TrainRide::meet(QQuickWindow *window)
{
    if (!window) {
        return;
    }
    connect(window, &QQuickWindow::frameSwapped, this, &TrainRide::next);
    connect(window, &QWindow::visibilityChanged, this, &TrainRide::look);
    window->installEventFilter(this);
    // The engine lives on Qt's device: it goes before the device does, item or not. Once a
    // window, however often the mode opens.
    if (!window->property("klangStage").toBool()) {
        connect(window, &QQuickWindow::sceneGraphInvalidated, window, &klang_stage_forget, Qt::DirectConnection);
        window->setProperty("klangStage", true);
    }
}

// Covered counts where the system says so: under Wayland a covered window gets no more frame
// callbacks, and Qt then calls it unexposed.
bool TrainRide::seen() const
{
    const QQuickWindow *shown = window();
    return isVisible() && shown && shown->isExposed() && shown->visibility() != QWindow::Hidden
        && shown->visibility() != QWindow::Minimized;
}

// Something changed who sees it: rest, or draw a fresh picture at once.
void TrainRide::look()
{
    if (!seen()) {
        klang_journey_rest(m_journey);
    }
    update();
}

bool TrainRide::eventFilter(QObject *, QEvent *event)
{
    if (event->type() == QEvent::Expose) {
        look();
    }
    return false;
}

// The frame is out: the next one, if something moves and somebody can see it.
void TrainRide::next()
{
    if (m_moving && seen()) {
        QTimer::singleShot(m_wait, this, &QQuickItem::update);
    }
}

void TrainRide::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    update();
}

void TrainRide::tell()
{
    const QByteArray stops = m_stops.toUtf8(), line = m_line.toUtf8(), spectrum = m_spectrum.toUtf8();
    const auto text = [](const QByteArray &bytes) { return Utf8{ bytes.constData(), size_t(bytes.size()) }; };
    const Told told{ text(stops), text(line), text(spectrum), float(m_level), float(m_low), float(m_mid),
                     float(m_high), float(m_lean.x()), float(m_lean.y()), m_beats, m_running, m_motion };
    klang_journey_tell(m_journey, &told);
}

// The player speaks more often than pictures are drawn: each word is taken as it comes.
void TrainRide::hear()
{
    if (seen()) {
        const QByteArray spectrum = m_spectrum.toUtf8();
        const Sounded sound{ { spectrum.constData(), size_t(spectrum.size()) }, float(m_level), float(m_low),
                             float(m_mid), float(m_high) };
        klang_journey_sound(m_journey, &sound);
    }
    update();
}

// The pictures the scene lacks: platform signs and the song's cover. Loading and preparing
// take milliseconds: the pool does that, the render thread only paints the signs.
void TrainRide::paint()
{
    Utf8 name{};
    while (Order *order = klang_journey_sign(m_journey, &name)) {
        const QString title = QString::fromUtf8(name.data, qsizetype(name.len));
        QImage sign(SignWidth, SignHeight, QImage::Format_RGBA8888);
        sign.fill(m_ground);
        QPainter painter(&sign);
        painter.fillRect(0, SignHeight - SignFoot, SignWidth, SignFoot, m_stripe);

        // A long title gets smaller, then loses its end.
        const int room = SignWidth - 2 * SignMargin;
        QFont font = m_font;
        font.setPixelSize(LargeTitle);
        while (font.pixelSize() > SmallTitle && QFontMetrics(font).horizontalAdvance(title) > room) {
            font.setPixelSize(font.pixelSize() - TitleStep);
        }
        painter.setFont(font);
        painter.setPen(m_ink);
        painter.drawText(QRect(SignMargin, 0, room, SignHeight - SignFoot), Qt::AlignCenter,
                         painter.fontMetrics().elidedText(title, Qt::ElideRight, room));
        painter.end();
        QThreadPool::globalInstance()->start([order, sign] { fill(order, sign); });
    }

    if (m_covered == m_cover) {
        return;
    }
    m_covered = m_cover;
    Order *order = klang_journey_cover(m_journey);
    QThreadPool::globalInstance()->start([order, path = QUrl(m_cover).toLocalFile(), none = m_ink] {
        QImage art(path);
        if (art.isNull()) {
            art = QImage(1, 1, QImage::Format_RGBA8888);
            art.fill(none);
        }
        fill(order, art.scaled(CoverSide, CoverSide, Qt::IgnoreAspectRatio, Qt::SmoothTransformation)
                        .convertToFormat(QImage::Format_RGBA8888));
    });
}

// From the render thread: QML hears of it on its own.
void TrainRide::report(bool ready, bool failed, int world)
{
    if (ready == m_ready && failed == m_failed && world == m_world) {
        return;
    }
    m_ready = ready;
    m_failed = failed;
    m_world = world;
    QMetaObject::invokeMethod(this, &TrainRide::stateChanged, Qt::QueuedConnection);
}

QSGNode *TrainRide::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    const QSize size = (boundingRect().size() * window()->effectiveDevicePixelRatio()).toSize();
    auto *ri = window()->rendererInterface();
    if (size.isEmpty() || ri->graphicsApi() != QSGRendererInterface::Vulkan) {
        delete old;
        report(false, !size.isEmpty(), -1);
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

    // The music may go on telling: unseen, the last picture stays.
    if (!seen()) {
        return old;
    }
    tell();
    paint();
    const Drawn drawn = klang_journey_draw(m_journey, &device, size.width(), size.height(),
                                           float(window()->screen()->refreshRate()));
    m_moving = drawn.moving;
    m_wait = int(drawn.waitMs);
    m_frames = int(drawn.frames);
    report(drawn.image != 0, drawn.failed, drawn.world);
    if (!drawn.image) {
        delete old;
        return nullptr;
    }

    auto *node = static_cast<RideNode *>(old);
    if (!node) {
        node = new RideNode;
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

extern "C" void klang_stage_register(int vulkan)
{
    if (vulkan) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Vulkan);
    }
    qmlRegisterType<TrainRide>("org.shrippen.klang.stage", 1, 0, "TrainRide");
}
