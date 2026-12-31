#include "train_ride.h"

#include <QtCore/QThreadPool>
#include <QtCore/QUrl>
#include <QtGui/QImage>
#include <QtGui/QPainter>

struct Order; // pictures.rs

namespace {
// The same layouts as in stage/train.rs.
struct Utf8 { const char *data; size_t len; };
struct Told { Utf8 stops, line, spectrum; float level, low, mid, high, leanX, leanY; int32_t beats; bool running, motion; };
struct Sounded { Utf8 spectrum; float level, low, mid, high; };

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
int32_t klang_journey_world(const Journey *);
void klang_order_fill(Order *, uint32_t width, uint32_t height, const uint8_t *);
Drawn klang_journey_draw(Journey *, const Device *, uint32_t width, uint32_t height, float refresh, uint32_t limit);
void klang_ride_claim();
void klang_ride_release(uint64_t device, uint64_t item);
}

namespace {
// Hands an RGBA8888 picture in; on any thread.
void fill(Order *order, const QImage &picture)
{
    klang_order_fill(order, picture.width(), picture.height(), picture.constBits());
}
} // namespace

TrainRide::TrainRide(QQuickItem *parent)
    : VulkanItem({ &klang_ride_claim, &klang_ride_release }, parent), m_journey(klang_journey_new())
{
    connect(this, &TrainRide::changed, this, &TrainRide::wake);
    connect(this, &TrainRide::sounded, this, &TrainRide::hear);
}

TrainRide::~TrainRide() { klang_journey_free(m_journey); }

void TrainRide::rest() { klang_journey_rest(m_journey); }

void TrainRide::blank() { turn(-1); }

void TrainRide::turn(int world)
{
    if (world != m_world) {
        m_world = world;
        news();
    }
}

Drawn TrainRide::draw(const Device &device, const QSize &size, float refresh)
{
    tell();
    paint();
    const Drawn drawn = klang_journey_draw(m_journey, &device, size.width(), size.height(), refresh, rate());
    // Without a picture there is no world to speak of.
    turn(drawn.image ? klang_journey_world(m_journey) : -1);
    return drawn;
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
    wake();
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
