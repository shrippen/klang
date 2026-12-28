#include "milkdrop_item.h"

#include <QtCore/QFileInfo>
#include <QtQuick/QQuickWindow>

namespace {
// The same layouts as in stage.rs and stage/milk.rs.
struct Utf8 { const char *data; size_t len; };
struct Properties { Utf8 folder, song, grid, favorites; double position; float energy; bool live, held, damped, onlyFavorites; };
struct Said { Utf8 preset; int32_t status, presets; bool cut; };
enum Wish { Next, Previous };
} // namespace

extern "C" {
Dancer *klang_dancer_new();
void klang_dancer_free(Dancer *);
void klang_dancer_tell(Dancer *, const Properties *);
void klang_dancer_hear(Dancer *, const Utf8 *);
void klang_dancer_wish(Dancer *, int32_t);
void klang_dancer_said(const Dancer *, Said *);
Drawn klang_dancer_draw(Dancer *, uint64_t key, const Device *, uint32_t width, uint32_t height, float refresh);
void klang_milk_claim();
void klang_milk_release(uint64_t device, uint64_t key);
}

MilkdropItem::MilkdropItem(QQuickItem *parent)
    : VulkanItem({ &klang_milk_claim, &klang_milk_release }, parent), m_dancer(klang_dancer_new())
{
    connect(this, &QQuickItem::windowChanged, this, &MilkdropItem::meetWindow);
    connect(this, &MilkdropItem::changed, this, &QQuickItem::update);
    connect(this, &MilkdropItem::sampled, this, &MilkdropItem::hear);
}

MilkdropItem::~MilkdropItem()
{
    disconnect(this, &QQuickItem::windowChanged, this, nullptr);
    klang_dancer_free(m_dancer);
}

QString MilkdropItem::presetName() const { return QFileInfo(m_preset).completeBaseName(); }

void MilkdropItem::next() { wish(Next); }

void MilkdropItem::previous() { wish(Previous); }

void MilkdropItem::wish(int which)
{
    klang_dancer_wish(m_dancer, which);
    update();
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
        return Drawn{ 0, 0, 0, true, false };
    }
    tell();
    const auto key = reinterpret_cast<uint64_t>(this);
    const Drawn drawn = klang_dancer_draw(m_dancer, key, &device, size.width(), size.height(), refresh);
    take();
    setDrawing(drawn.moving);
    return drawn;
}

void MilkdropItem::tell()
{
    const QByteArray folder = m_folder.toUtf8(), song = m_song.toUtf8(), grid = m_grid.toUtf8(),
                     favorites = m_favorites.toUtf8();
    const auto text = [](const QByteArray &bytes) { return Utf8{ bytes.constData(), size_t(bytes.size()) }; };
    const Properties told{ text(folder), text(song), text(grid), text(favorites), m_position, float(m_energy),
                           m_live, m_held, m_damped, m_onlyFavorites };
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
    update();
}

// From the render thread, while the GUI waits: what has changed is told.
void MilkdropItem::take()
{
    Said said{};
    klang_dancer_said(m_dancer, &said);
    const auto status = Status(said.status);
    const QString preset = QString::fromUtf8(said.preset.data, qsizetype(said.preset.len));
    if (status != m_status || said.presets != m_presets || said.cut != m_cut || preset != m_preset) {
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
    if (m_drawing) {
        m_drawing = false;
        Q_EMIT stateChanged();
    }
}

void MilkdropItem::blank() { setDrawing(false); }
