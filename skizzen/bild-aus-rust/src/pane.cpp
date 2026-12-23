#include "pane.h"

#include <QtCore/QFile>
#include <QtGui/QImage>
#include <QtGui/QOpenGLContext>
#include <QtGui/QOpenGLExtraFunctions>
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
Painter *painter_linked(int scene);
// File descriptors of a new picture and its semaphores; the same layout as `Handles` in link.rs.
struct Link { int memory; int drawn; int read; uint64_t bytes; };
Link painter_link(Painter *, uint32_t width, uint32_t height);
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

// OpenGL's end of the picture: the texture over Vulkan's memory, and the two semaphores.
class Bridge
{
public:
    Bridge(const Link &link, QSize size) : size(size)
    {
        auto *gl = QOpenGLContext::currentContext()->extraFunctions();
        call<void(GLsizei, GLuint *)>("glCreateMemoryObjectsEXT")(1, &m_memory);
        const GLint alone = GL_TRUE;
        call<void(GLuint, GLenum, const GLint *)>("glMemoryObjectParameterivEXT")(m_memory, DedicatedMemory, &alone);
        call<void(GLuint, GLuint64, GLenum, GLint)>("glImportMemoryFdEXT")(m_memory, link.bytes, OpaqueFd, link.memory);
        gl->glGenTextures(1, &texture);
        gl->glBindTexture(GL_TEXTURE_2D, texture);
        call<void(GLenum, GLsizei, GLenum, GLsizei, GLsizei, GLuint, GLuint64)>("glTexStorageMem2DEXT")(
            GL_TEXTURE_2D, 1, GL_RGBA8, size.width(), size.height(), m_memory, 0);
        gl->glBindTexture(GL_TEXTURE_2D, 0);

        GLuint both[2];
        call<void(GLsizei, GLuint *)>("glGenSemaphoresEXT")(2, both);
        m_drawn = both[0];
        m_read = both[1];
        auto take = call<void(GLuint, GLenum, GLint)>("glImportSemaphoreFdEXT");
        take(m_drawn, OpaqueFd, link.drawn);
        take(m_read, OpaqueFd, link.read);
        m_signal = call<Gate>("glSignalSemaphoreEXT");
        m_wait = call<Gate>("glWaitSemaphoreEXT");
        if (const GLenum error = gl->glGetError()) {
            qFatal("OpenGL does not take the picture: 0x%x", error);
        }
    }

    ~Bridge()
    {
        auto *gl = QOpenGLContext::currentContext()->extraFunctions();
        gl->glDeleteTextures(1, &texture);
        const GLuint both[] = { m_drawn, m_read };
        call<void(GLsizei, const GLuint *)>("glDeleteSemaphoresEXT")(2, both);
        call<void(GLsizei, const GLuint *)>("glDeleteMemoryObjectsEXT")(1, &m_memory);
    }

    // All that Qt sampled so far is read. Flushed, or Vulkan would wait for an order never sent.
    void give()
    {
        if (m_given) {
            m_signal(m_read, 0, nullptr, 1, &texture, &Layout);
            QOpenGLContext::currentContext()->functions()->glFlush();
        }
        m_given = true;
    }

    // What Qt draws from here on waits, on the card, for the new picture.
    void take() { m_wait(m_drawn, 0, nullptr, 1, &texture, &Layout); }

    const QSize size;
    GLuint texture = 0;

private:
    using Gate = void(GLuint, GLuint, const GLuint *, GLuint, const GLuint *, const GLenum *);
    static constexpr GLenum DedicatedMemory = 0x9581, OpaqueFd = 0x9586;
    static constexpr GLenum Layout = 0x9591; // GL_LAYOUT_SHADER_READ_ONLY_EXT

    template<typename F>
    static F *call(const char *name)
    {
        auto *found = QOpenGLContext::currentContext()->getProcAddress(name);
        if (!found) {
            qFatal("OpenGL lacks %s", name);
        }
        return reinterpret_cast<F *>(found);
    }

    GLuint m_memory = 0, m_drawn = 0, m_read = 0;
    Gate *m_signal = nullptr, *m_wait = nullptr;
    bool m_given = false;
};

Pane::~Pane() = default;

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
    m_bridge.reset();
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

    if (!m_painter && way == Way::Linked) {
        if (window()->rendererInterface()->graphicsApi() != QSGRendererInterface::OpenGL) {
            qFatal("the linked way needs Qt on OpenGL");
        }
        m_painter = painter_linked(scene);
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
    } else if (way == Way::Linked) {
        std::unique_ptr<Bridge> before;
        if (!m_bridge || m_bridge->size != size || !node->texture()) {
            before = std::move(m_bridge);
            m_bridge = std::make_unique<Bridge>(painter_link(m_painter, size.width(), size.height()), size);
            node->setTexture(QNativeInterface::QSGOpenGLTexture::fromNative(m_bridge->texture, window(), size));
        }
        m_bridge->give();
        painter_draw(m_painter, size.width(), size.height(), m_time, m_level, nullptr);
        m_bridge->take();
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
