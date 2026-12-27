// The 3D train ride as a QML item. Qt offers cxx-qt no scene graph, so this part is C++;
// what it shows is drawn in Rust (stage.rs).
#pragma once

#include <QtGui/QColor>
#include <QtGui/QFont>
#include <QtQuick/QQuickItem>

#include <optional>

struct Journey; // journey.rs
struct Order;   // pictures.rs

class TrainRide : public QQuickItem
{
    Q_OBJECT
    // JSON texts, see journey.rs.
    Q_PROPERTY(QString stops MEMBER m_stops NOTIFY changed)
    Q_PROPERTY(QString line MEMBER m_line NOTIFY changed)
    Q_PROPERTY(QString spectrum MEMBER m_spectrum NOTIFY sounded)
    Q_PROPERTY(qreal level MEMBER m_level NOTIFY sounded)
    Q_PROPERTY(qreal low MEMBER m_low NOTIFY sounded)
    Q_PROPERTY(qreal mid MEMBER m_mid NOTIFY sounded)
    Q_PROPERTY(qreal high MEMBER m_high NOTIFY sounded)
    Q_PROPERTY(int beats MEMBER m_beats NOTIFY changed)
    Q_PROPERTY(bool running MEMBER m_running NOTIFY changed)
    Q_PROPERTY(bool motion MEMBER m_motion NOTIFY changed)
    Q_PROPERTY(QPointF lean MEMBER m_lean NOTIFY changed)
    // The file of the song's cover, "" for none.
    Q_PROPERTY(QString cover MEMBER m_cover NOTIFY changed)
    Q_PROPERTY(QFont signFont MEMBER m_font NOTIFY changed)
    Q_PROPERTY(QColor signGround MEMBER m_ground NOTIFY changed)
    Q_PROPERTY(QColor signInk MEMBER m_ink NOTIFY changed)
    Q_PROPERTY(QColor signStripe MEMBER m_stripe NOTIFY changed)
    // A picture is shown / the engine cannot be used / the heard song's world, -1 none.
    Q_PROPERTY(bool ready READ ready NOTIFY stateChanged)
    Q_PROPERTY(bool failed READ failed NOTIFY stateChanged)
    Q_PROPERTY(int world READ world NOTIFY stateChanged)
    // Pictures drawn so far, for tests; it tells of no change.
    Q_PROPERTY(int frames READ frames)

public:
    explicit TrainRide(QQuickItem *parent = nullptr);
    ~TrainRide() override;

    bool ready() const { return m_ready; }
    bool failed() const { return m_failed; }
    int world() const { return m_world; }
    int frames() const { return m_frames; }

Q_SIGNALS:
    void changed();
    void sounded();
    void stateChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;
    void geometryChange(const QRectF &now, const QRectF &before) override;
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void meet(QQuickWindow *window);
    bool seen() const;
    void look();
    void next();
    void tell();
    void hear();
    void paint();
    void report(bool ready, bool failed, int world);

    Journey *m_journey;
    QString m_stops, m_line, m_spectrum, m_cover;
    std::optional<QString> m_covered;
    qreal m_level = 0, m_low = 0, m_mid = 0, m_high = 0;
    int m_beats = 0, m_world = -1, m_wait = 0, m_frames = 0;
    bool m_running = false, m_motion = true, m_moving = false, m_ready = false, m_failed = false;
    QPointF m_lean;
    QFont m_font;
    QColor m_ground, m_ink, m_stripe;
};
