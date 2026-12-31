// A QML item whose picture is drawn in Rust on Qt's Vulkan device. Qt offers cxx-qt no
// scene graph, so this part is C++.
//
//   VulkanItem (window, visibility, Qt's device and node)
//     └─ TrainRide, GlobeItem, MilkdropItem (what is told, what is drawn)
#pragma once

#include <QtCore/QDeadlineTimer>
#include <QtCore/QTimer>
#include <QtQuick/QQuickItem>

#include <cstddef>
#include <cstdint>

// The same layouts as in stage.rs.
struct Device { uint64_t instance, card, device; uint32_t api, family, queue; };
struct Drawn { uint64_t image; uint32_t waitMs, frames; bool moving, failed, wake; };

// The engine that draws for a kind of item: each picture on screen claims it, and releases
// it when it goes, naming its item. Both on the render thread.
struct EngineHold { void (*claim)(); void (*release)(uint64_t device, uint64_t item); };

class VulkanItem : public QQuickItem
{
    Q_OBJECT
    // A picture is shown / the engine cannot be used.
    Q_PROPERTY(bool ready READ ready NOTIFY stateChanged)
    Q_PROPERTY(bool failed READ failed NOTIFY stateChanged)
    // Somebody can see the item: a minimized or covered window says no.
    Q_PROPERTY(bool exposed READ exposed NOTIFY exposedChanged)
    // Pictures drawn so far, for tests; it tells of no change.
    Q_PROPERTY(int frames READ frames)
    // Pictures a second at most, 0: as the screen.
    Q_PROPERTY(int rate MEMBER m_rate NOTIFY rateChanged)

public:
    ~VulkanItem() override;

    bool ready() const { return m_ready; }
    bool failed() const { return m_failed; }
    bool exposed() const { return m_exposed; }
    int frames() const { return m_frames; }

Q_SIGNALS:
    void stateChanged();
    void exposedChanged();
    void rateChanged();

protected:
    VulkanItem(EngineHold engine, QQuickItem *parent);

    // Somebody can see the item.
    bool seen() const;
    // From `draw` or `blank`: a property of the subclass changed. Told with `stateChanged`.
    void news() { m_news = true; }
    // Something shows: a picture is wanted, at once or when the next one is due.
    void wake();
    uint32_t rate() const { return uint32_t(qMax(m_rate, 0)); }

    // Draws on the render thread; only asked for while the item is seen.
    virtual Drawn draw(const Device &device, const QSize &size, float refresh) = 0;
    // Nobody sees the item.
    virtual void rest() = 0;
    // There can be no picture: what the subclass told of one goes.
    virtual void blank() = 0;

    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;
    void geometryChange(const QRectF &now, const QRectF &before) override;
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void meet(QQuickWindow *window);
    void look();
    void next();
    void report(bool ready, bool failed);

    const EngineHold m_engine;
    // Runs out when the next picture is due.
    QTimer m_timer;
    QDeadlineTimer m_due;
    int m_frames = 0, m_rate = 60;
    bool m_moving = false, m_exposed = false, m_ready = false, m_failed = false, m_news = false;
};
