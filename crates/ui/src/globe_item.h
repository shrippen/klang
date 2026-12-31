// The night globe of radio stations as a QML item: the places, the eye, the chosen place.
// What it shows is drawn in Rust (stage/globe.rs).
#pragma once

#include "vulkan_item.h"

#include <QtGui/QFont>
#include <QtGui/QVector3D>

#include <optional>

struct Atlas; // atlas.rs

class GlobeItem : public VulkanItem
{
    Q_OBJECT
    // JSON, as KlangApp.places, with the names as they are to be written.
    Q_PROPERTY(QString places MEMBER m_places NOTIFY changed)
    // The id of the chosen place, "" none; whether it sounds, and how loud (0..1).
    Q_PROPERTY(QString chosen MEMBER m_chosen NOTIFY changed)
    Q_PROPERTY(bool playing MEMBER m_playing NOTIFY changed)
    Q_PROPERTY(qreal level MEMBER m_level NOTIFY changed)
    Q_PROPERTY(bool motion MEMBER m_motion NOTIFY changed)
    // The share of the width under a card at the right: the globe stands in what stays free.
    Q_PROPERTY(qreal beside MEMBER m_beside NOTIFY changed)
    Q_PROPERTY(QFont nameFont MEMBER m_font NOTIFY changed)
    // The eye is on its way by itself: gliding or flying.
    Q_PROPERTY(bool moving READ moving NOTIFY movingChanged)

public:
    explicit GlobeItem(QQuickItem *parent = nullptr);
    ~GlobeItem() override;

    bool moving() const { return m_moving; }

    // Degrees north, degrees east, radii above the ground.
    Q_INVOKABLE void look(qreal lat, qreal lon, qreal height);
    Q_INVOKABLE QVector3D eye() const;
    // In item heights (per second for glide); the ground follows the pointer.
    Q_INVOKABLE void drag(qreal dx, qreal dy);
    Q_INVOKABLE void glide(qreal vx, qreal vy);
    Q_INVOKABLE void zoom(qreal factor);
    Q_INVOKABLE void fly(const QString &id);
    // The id of the place at a point of the item or under the crosshair, "" none; `reach`
    // in pixels of a picture 1080 high.
    Q_INVOKABLE QString placeAt(qreal x, qreal y, qreal reach);
    Q_INVOKABLE QString underCross(qreal reach);
    // The place on the same spot as `id` (a town's area, an area's town), "" none.
    Q_INVOKABLE QString twin(const QString &id) const;
    // The last part of the time zone's name, e.g. "Sao_Paulo".
    Q_INVOKABLE QString zoneCity() const;
    // Time has passed: the sun has moved on.
    Q_INVOKABLE void tick();

Q_SIGNALS:
    void changed();
    void movingChanged();

protected:
    Drawn draw(const Device &device, const QSize &size, float refresh) override;
    void rest() override;
    void blank() override {}

private:
    void tell();
    void build();
    void write();
    // After something moved or may have stopped.
    void follow();

    Atlas *m_atlas;
    QString m_places, m_chosen;
    std::optional<QString> m_built;
    qreal m_level = 0, m_beside = 0;
    bool m_playing = false, m_motion = true, m_moving = false;
    QFont m_font;
};
