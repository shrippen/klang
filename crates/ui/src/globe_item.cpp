#include "globe_item.h"

#include <QtCore/QTimeZone>
#include <QtCore/QThreadPool>
#include <QtGui/QFontMetrics>
#include <QtGui/QImage>
#include <QtGui/QPainter>

struct Order; // pictures.rs
struct Build; // atlas.rs

namespace {
// The same layouts as in stage.rs and stage/globe.rs.
struct Utf8 { const char *data; size_t len; };
struct Told { Utf8 chosen; float level; bool playing, motion; float beside; };
struct Eye { float lat, lon, height; };

// A name's picture: its height, the size of its letters and the room to each side.
constexpr int NameHeight = 96, NamePixels = 56, NameMargin = 20;
// Rows of an image are padded to this many bytes.
constexpr int RowBytes = 4;
} // namespace

extern "C" {
Atlas *klang_atlas_new();
void klang_atlas_free(Atlas *);
void klang_atlas_tell(Atlas *, const Told *);
void klang_atlas_look(Atlas *, const Eye *);
Eye klang_atlas_eye(const Atlas *);
void klang_atlas_drag(Atlas *, float, float);
void klang_atlas_glide(Atlas *, float, float);
void klang_atlas_zoom(Atlas *, float);
void klang_atlas_fly(Atlas *, Utf8);
Utf8 klang_atlas_place_at(Atlas *, float x, float y, float reach);
Utf8 klang_atlas_under_cross(Atlas *, float reach);
Utf8 klang_atlas_twin(const Atlas *, Utf8);
bool klang_atlas_moving(const Atlas *);
void klang_atlas_tick(Atlas *);
void klang_atlas_rest(Atlas *);
Build *klang_atlas_order(Atlas *, Utf8 places);
size_t klang_build_len(const Build *);
Utf8 klang_build_name(const Build *, size_t);
void klang_build_shape(Build *, size_t, float);
void klang_build_finish(Build *);
Order *klang_atlas_name(Atlas *, Utf8 *);
void klang_order_ink(Order *, uint32_t width, uint32_t height, const uint8_t *);
Drawn klang_atlas_draw(Atlas *, const Device *, uint32_t width, uint32_t height, float refresh, uint32_t limit);
void klang_globe_claim();
void klang_globe_release(uint64_t device, uint64_t item);
}

namespace {
Utf8 utf8(const QByteArray &bytes) { return { bytes.constData(), size_t(bytes.size()) }; }
QString text(Utf8 told) { return QString::fromUtf8(told.data, qsizetype(told.len)); }

int nameWidth(const QFontMetrics &metrics, const QString &name)
{
    const int width = metrics.horizontalAdvance(name) + 2 * NameMargin;
    return (width + RowBytes - 1) / RowBytes * RowBytes;
}

QFont sized(QFont font)
{
    font.setPixelSize(NamePixels);
    return font;
}
} // namespace

GlobeItem::GlobeItem(QQuickItem *parent)
    : VulkanItem({ &klang_globe_claim, &klang_globe_release }, parent), m_atlas(klang_atlas_new())
{
    connect(this, &GlobeItem::changed, this, &GlobeItem::wake);
}

GlobeItem::~GlobeItem() { klang_atlas_free(m_atlas); }

void GlobeItem::rest() { klang_atlas_rest(m_atlas); }

Drawn GlobeItem::draw(const Device &device, const QSize &size, float refresh)
{
    build();
    tell();
    write();
    const Drawn drawn = klang_atlas_draw(m_atlas, &device, size.width(), size.height(), refresh, rate());
    follow();
    return drawn;
}

void GlobeItem::tell()
{
    const QByteArray chosen = m_chosen.toUtf8();
    const Told told{ utf8(chosen), float(m_level), m_playing, m_motion, float(m_beside) };
    klang_atlas_tell(m_atlas, &told);
}

// From the render thread too: QML hears of it on its own.
void GlobeItem::follow()
{
    const bool moving = klang_atlas_moving(m_atlas);
    if (moving != m_moving) {
        m_moving = moving;
        QMetaObject::invokeMethod(this, &GlobeItem::movingChanged, Qt::QueuedConnection);
    }
}

// Thousands of names to measure, meshes and the map to prepare: the pool does that.
void GlobeItem::build()
{
    if (m_built == m_places) {
        return;
    }
    m_built = m_places;
    const QByteArray places = m_places.toUtf8();
    Build *job = klang_atlas_order(m_atlas, utf8(places));
    QThreadPool::globalInstance()->start([job, font = sized(m_font)] {
        const QFontMetrics metrics(font);
        const size_t count = klang_build_len(job);
        for (size_t i = 0; i < count; ++i) {
            const int width = nameWidth(metrics, text(klang_build_name(job, i)));
            klang_build_shape(job, i, float(width) / NameHeight);
        }
        klang_build_finish(job);
    });
}

// The names that have just found room.
void GlobeItem::write()
{
    Utf8 told{};
    while (Order *order = klang_atlas_name(m_atlas, &told)) {
        const QString name = text(told);
        QThreadPool::globalInstance()->start([order, name, font = sized(m_font)] {
            const int width = nameWidth(QFontMetrics(font), name);
            QImage picture(width, NameHeight, QImage::Format_Grayscale8);
            picture.fill(Qt::black);
            QPainter painter(&picture);
            painter.setFont(font);
            painter.setPen(Qt::white);
            painter.drawText(QRect(NameMargin, 0, width - 2 * NameMargin, NameHeight),
                             Qt::AlignVCenter | Qt::AlignLeft, name);
            painter.end();
            klang_order_ink(order, picture.width(), picture.height(), picture.constBits());
        });
    }
}

void GlobeItem::look(qreal lat, qreal lon, qreal height)
{
    const Eye eye{ float(lat), float(lon), float(height) };
    klang_atlas_look(m_atlas, &eye);
    follow();
    wake();
}

QVector3D GlobeItem::eye() const
{
    const Eye eye = klang_atlas_eye(m_atlas);
    return { eye.lat, eye.lon, eye.height };
}

void GlobeItem::drag(qreal dx, qreal dy)
{
    klang_atlas_drag(m_atlas, float(dx), float(dy));
    follow();
    wake();
}

void GlobeItem::glide(qreal vx, qreal vy)
{
    tell();
    klang_atlas_glide(m_atlas, float(vx), float(vy));
    follow();
    wake();
}

void GlobeItem::zoom(qreal factor)
{
    klang_atlas_zoom(m_atlas, float(factor));
    follow();
    wake();
}

void GlobeItem::fly(const QString &id)
{
    tell();
    const QByteArray bytes = id.toUtf8();
    klang_atlas_fly(m_atlas, utf8(bytes));
    follow();
    wake();
}

QString GlobeItem::placeAt(qreal x, qreal y, qreal reach)
{
    if (width() <= 0 || height() <= 0) {
        return {};
    }
    return text(klang_atlas_place_at(m_atlas, float(x / width()), float(y / height()), float(reach)));
}

QString GlobeItem::underCross(qreal reach)
{
    return text(klang_atlas_under_cross(m_atlas, float(reach)));
}

QString GlobeItem::twin(const QString &id) const
{
    const QByteArray bytes = id.toUtf8();
    return text(klang_atlas_twin(m_atlas, utf8(bytes)));
}

QString GlobeItem::zoneCity() const
{
    return QString::fromLatin1(QTimeZone::systemTimeZoneId()).section(QLatin1Char('/'), -1);
}

void GlobeItem::tick()
{
    klang_atlas_tick(m_atlas);
    wake();
}
