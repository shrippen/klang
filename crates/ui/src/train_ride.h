// The 3D train ride as a QML item: its stops, their signs, the cover, the world and the
// sound. What it shows is drawn in Rust (stage/train.rs).
#pragma once

#include "vulkan_item.h"

#include <QtGui/QColor>
#include <QtGui/QFont>

#include <optional>

struct Journey; // journey.rs

class TrainRide : public VulkanItem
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
    // The heard song's world, -1 none.
    Q_PROPERTY(int world READ world NOTIFY stateChanged)

public:
    explicit TrainRide(QQuickItem *parent = nullptr);
    ~TrainRide() override;

    int world() const { return m_world; }

Q_SIGNALS:
    void changed();
    void sounded();

protected:
    Drawn draw(const Device &device, const QSize &size, float refresh) override;
    void rest() override;
    void blank() override;

private:
    void tell();
    void hear();
    void paint();
    void turn(int world);

    Journey *m_journey;
    QString m_stops, m_line, m_spectrum, m_cover;
    std::optional<QString> m_covered;
    qreal m_level = 0, m_low = 0, m_mid = 0, m_high = 0;
    int m_beats = 0, m_world = -1;
    bool m_running = false, m_motion = true;
    QPointF m_lean;
    QFont m_font;
    QColor m_ground, m_ink, m_stripe;
};
