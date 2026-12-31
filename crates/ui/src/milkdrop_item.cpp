#include "milkdrop_item.h"

#include <QtCore/QFileInfo>
#include <QtQuick/QQuickWindow>

namespace {
// The same layouts as in stage.rs and stage/milk.rs.
struct Utf8 { const char *data; size_t len; };
struct Properties { Utf8 folder, song, grid, favorites, follow, title; double position; float energy; int32_t stocked; bool live, held, damped, onlyFavorites, mute; };
struct Said { Utf8 preset, missing, fingerprint; int32_t status, presets; bool cut, dark, noFavorite; };
enum Wish { Next, Previous };
} // namespace

extern "C" {
Dancer *klang_dancer_new();
void klang_dancer_free(Dancer *);
void klang_dancer_tell(Dancer *, const Properties *);
void klang_dancer_hear(Dancer *, const Utf8 *);
void klang_dancer_wish(Dancer *, int32_t);
void klang_dancer_rest(Dancer *);
void klang_dancer_said(const Dancer *, Said *);
Drawn klang_dancer_draw(Dancer *, uint64_t key, const Device *, uint32_t width, uint32_t height, float refresh, uint32_t limit);
void klang_milk_claim();
void klang_milk_release(uint64_t device, uint64_t key);
}

MilkdropItem::MilkdropItem(QQuickItem *parent)
    : VulkanItem({ &klang_milk_claim, &klang_milk_release }, parent), m_dancer(klang_dancer_new())
{
    connect(this, &QQuickItem::windowChanged, this, &MilkdropItem::meetWindow);
    connect(this, &MilkdropItem::changed, this, &MilkdropItem::wake);
    connect(this, &MilkdropItem::sampled, this, &MilkdropItem::hear);
    items().append(this);
}

MilkdropItem::~MilkdropItem()
{
    items().removeOne(this);
    disconnect(this, &QQuickItem::windowChanged, this, nullptr);
    klang_dancer_free(m_dancer);
}

QList<MilkdropItem *> &MilkdropItem::items()
{
    static QList<MilkdropItem *> all;
    return all;
}

// From the render thread while the GUI waits: the others are drawn in a later frame.
void MilkdropItem::wakeOthers()
{
    for (MilkdropItem *other : std::as_const(items())) {
        if (other != this && other->window() == window()) {
            QMetaObject::invokeMethod(other, &MilkdropItem::wake, Qt::QueuedConnection);
        }
    }
}

QString MilkdropItem::presetName() const { return QFileInfo(m_preset).completeBaseName(); }

void MilkdropItem::next() { wish(Next); }

void MilkdropItem::previous() { wish(Previous); }

void MilkdropItem::wish(int which)
{
    klang_dancer_wish(m_dancer, which);
    wake();
}

// The engine is made only once the window has shown a picture: opening it must not wait.
void MilkdropItem::meetWindow(QQuickWindow *window)
{
    disconnect(m_swap);
    m_presented = false;
    if (window) {
        // Both on the render thread.
        m_swap = connect(window, &QQuickWindow::frameSwapped, this, [this] { m_presented = true; },
                         Qt::DirectConnection);
    }
}

Drawn MilkdropItem::draw(const Device &device, const QSize &size, float refresh)
{
    if (!m_presented) {
        return Drawn{ 0, 0, 0, true, false, false };
    }
    tell();
    const auto key = reinterpret_cast<uint64_t>(this);
    const Drawn drawn = klang_dancer_draw(m_dancer, key, &device, size.width(), size.height(), refresh, rate());
    take();
    setDrawing(drawn.moving);
    if (drawn.wake) {
        wakeOthers();
    }
    return drawn;
}

void MilkdropItem::tell()
{
    const QByteArray folder = m_folder.toUtf8(), song = m_song.toUtf8(), grid = m_grid.toUtf8(),
                     favorites = m_favorites.toUtf8(), follow = m_follow.toUtf8(), title = m_title.toUtf8();
    const auto text = [](const QByteArray &bytes) { return Utf8{ bytes.constData(), size_t(bytes.size()) }; };
    const Properties told{ text(folder), text(song), text(grid), text(favorites), text(follow), text(title), m_position, float(m_energy),
                           m_stocked, m_live, m_held, m_damped, m_onlyFavorites, m_mute };
    klang_dancer_tell(m_dancer, &told);
}

void MilkdropItem::hear()
{
    if (!seen()) {
        return;
    }
    const QByteArray samples = m_samples.toUtf8();
    const Utf8 heard{ samples.constData(), size_t(samples.size()) };
    klang_dancer_hear(m_dancer, &heard);
    wake();
}

// From the render thread, while the GUI waits: what has changed is told.
void MilkdropItem::take()
{
    Said said{};
    klang_dancer_said(m_dancer, &said);
    const auto status = Status(said.status);
    const QString preset = QString::fromUtf8(said.preset.data, qsizetype(said.preset.len));
    const QString missing = QString::fromUtf8(said.missing.data, qsizetype(said.missing.len));
    const QString fingerprint = QString::fromUtf8(said.fingerprint.data, qsizetype(said.fingerprint.len));
    if (status != m_status || said.presets != m_presets || said.cut != m_cut || said.dark != m_dark
        || preset != m_preset || missing != m_missing || fingerprint != m_fingerprint
        || said.noFavorite != m_noFavorite) {
        m_fingerprint = fingerprint;
        m_noFavorite = said.noFavorite;
        m_missing = missing;
        m_dark = said.dark;
        m_status = status;
        m_presets = said.presets;
        m_cut = said.cut;
        m_preset = preset;
        news();
    }
}

void MilkdropItem::setDrawing(bool drawing)
{
    if (drawing != m_drawing) {
        m_drawing = drawing;
        news();
    }
}

// On the GUI thread, as `seen` changed.
void MilkdropItem::rest()
{
    klang_dancer_rest(m_dancer);
    if (m_drawing) {
        m_drawing = false;
        Q_EMIT stateChanged();
    }
}

void MilkdropItem::blank() { setDrawing(false); }
