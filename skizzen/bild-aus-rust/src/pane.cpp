#include "pane.h"

#include <QtCore/QFile>
#include <QtGui/QImage>
#include <QtGui/QSurfaceFormat>
#include <QtGui/QVulkanFunctions>
#include <QtGui/QVulkanInstance>
#include <QtQml/QQmlEngine>
#include <QtQml/QQmlPropertyMap>
#include <QtQuick/QQuickGraphicsConfiguration>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/qsgtexture_platform.h>

extern "C" {
Painter *painter_shared(VkInstance instance, uint32_t api, VkPhysicalDevice card, VkDevice device,
                        uint32_t family, uint32_t queue, int scene);
Painter *painter_copied(int scene);
// Draws. Shared: returns the image, ready to be sampled. Copied: fills `pixels`, returns null.
VkImage painter_draw(Painter *, uint32_t width, uint32_t height, float time, float level, uint8_t *pixels);
void painter_free(Painter *);
void painter_swapped();
}

namespace {

Way way = Way::Shared;
int scene = 0;

QString setting(const char *name, const char *otherwise)
{
    return qEnvironmentVariable(name, QString::fromLatin1(otherwise));
}

} // namespace

Pane::Pane(QQuickItem *parent) : QQuickItem(parent)
{
    setFlag(ItemHasContents);
    connect(this, &Pane::changed, this, &QQuickItem::update);
    connect(this, &QQuickItem::windowChanged, this, &Pane::meet);
}

void Pane::meet(QQuickWindow *window)
{
    if (!window) {
        return;
    }
    if (way == Way::Shared) {
        QQuickGraphicsConfiguration config = window->graphicsConfiguration();
        // wgpu takes these as enabled where the card has them (`required_device_extensions`,
        // logged at info); Qt leaves out what the card lacks.
        config.setDeviceExtensions({ "VK_KHR_swapchain_mutable_format", "VK_KHR_incremental_present",
                                     "VK_EXT_robustness2", "VK_KHR_external_memory_fd",
                                     "VK_EXT_external_memory_dma_buf", "VK_EXT_memory_budget",
                                     "VK_EXT_image_drm_format_modifier", "VK_GOOGLE_display_timing" });
        window->setGraphicsConfiguration(config);
    }
    connect(window, &QQuickWindow::frameSwapped, this, [] { painter_swapped(); }, Qt::DirectConnection);
    // The next frame as soon as this one is out: QML's own clock ticks at 60 Hz without vsync.
    connect(window, &QQuickWindow::frameSwapped, this, &QQuickItem::update);
    // The painter lives on Qt's device: it goes before the device does.
    connect(window, &QQuickWindow::sceneGraphInvalidated, this, &Pane::drop, Qt::DirectConnection);
}

void Pane::drop()
{
    if (m_painter) {
        painter_free(m_painter);
        m_painter = nullptr;
    }
}

QSGNode *Pane::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    const QSize size = (QSizeF(width(), height()) * window()->effectiveDevicePixelRatio()).toSize();
    if (size.isEmpty()) {
        delete old;
        return nullptr;
    }

    if (!m_painter && way == Way::Copied) {
        m_painter = painter_copied(scene);
    }
    if (!m_painter && way == Way::Shared) {
        using RI = QSGRendererInterface;
        auto *ri = window()->rendererInterface();
        if (ri->graphicsApi() != RI::Vulkan) {
            qFatal("the shared way needs Qt on Vulkan");
        }
        auto *instance = static_cast<QVulkanInstance *>(ri->getResource(window(), RI::VulkanInstanceResource));
        const QVersionNumber api = instance->apiVersion();
        m_painter = painter_shared(
            instance->vkInstance(), VK_MAKE_API_VERSION(0, api.majorVersion(), api.minorVersion(), 0),
            *static_cast<VkPhysicalDevice *>(ri->getResource(window(), RI::PhysicalDeviceResource)),
            *static_cast<VkDevice *>(ri->getResource(window(), RI::DeviceResource)),
            *static_cast<uint32_t *>(ri->getResource(window(), RI::GraphicsQueueFamilyIndexResource)),
            *static_cast<uint32_t *>(ri->getResource(window(), RI::GraphicsQueueIndexResource)), scene);
    }

    auto *node = static_cast<QSGSimpleTextureNode *>(old);
    if (!node) {
        node = new QSGSimpleTextureNode;
        node->setOwnsTexture(true);
        node->setFiltering(QSGTexture::Linear);
    }

    if (way == Way::Shared) {
        const VkImage image = painter_draw(m_painter, size.width(), size.height(), m_time, m_level, nullptr);
        auto *shown = node->texture();
        const auto *native = shown ? shown->nativeInterface<QNativeInterface::QSGVulkanTexture>() : nullptr;
        // The same image as last time holds the new picture: nothing to hand over.
        if (!native || native->nativeImage() != image) {
            node->setTexture(QNativeInterface::QSGVulkanTexture::fromNative(
                image, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, window(), size));
        }
    } else {
        QImage picture(size, QImage::Format_RGBA8888_Premultiplied);
        painter_draw(m_painter, size.width(), size.height(), m_time, m_level, picture.bits());
        node->setTexture(window()->createTextureFromImage(picture, QQuickWindow::TextureIsOpaque));
    }

    node->setRect(boundingRect());
    node->markDirty(QSGNode::DirtyMaterial);
    return node;
}

// Before the application starts: which way, and what QML knows of the run.
extern "C" void trial_begin(int chosen, int drawn)
{
    way = static_cast<Way>(chosen);
    scene = drawn;
    if (way == Way::Shared) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Vulkan);
    }

    // Frames as fast as they come, unless the run is to follow the screen.
    if (setting("TRIAL_VSYNC", "0") == u"0") {
        QSurfaceFormat format = QSurfaceFormat::defaultFormat();
        format.setSwapInterval(0);
        QSurfaceFormat::setDefaultFormat(format);
    }

    qmlRegisterType<Pane>("bild.pane", 1, 0, "Pane");
    qmlRegisterSingletonType<QQmlPropertyMap>("bild.pane", 1, 0, "Trial", [](QQmlEngine *, QJSEngine *) -> QObject * {
        auto *map = QQmlPropertyMap::create();
        map->insert(QStringLiteral("width"), setting("TRIAL_WIDTH", "1280").toInt());
        map->insert(QStringLiteral("height"), setting("TRIAL_HEIGHT", "800").toInt());
        map->insert(QStringLiteral("seconds"), setting("TRIAL_SECONDS", "10").toInt());
        map->insert(QStringLiteral("restless"), setting("TRIAL_RESTLESS", "0") == u"1");
        map->insert(QStringLiteral("shot"), setting("TRIAL_SHOT", ""));
        map->insert(QStringLiteral("name"), setting("TRIAL_WAY", "shared") + u" / " + setting("TRIAL_SCENE", "room"));
        return map;
    });
}
