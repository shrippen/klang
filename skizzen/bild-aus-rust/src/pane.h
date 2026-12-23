#pragma once

#include <QtQuick/QQuickItem>

#include <memory>

struct Painter; // in Rust, painter.rs
class Bridge; // OpenGL's end of the linked way, pane.cpp

// How the picture reaches the window. Same numbers as `Way` in painter.rs.
enum class Way { Shared = 0, Copied = 1, Linked = 2 };

// Shows the picture Rust draws. Everything about the painter happens on Qt's render thread.
class Pane : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(qreal time MEMBER m_time NOTIFY changed)
    Q_PROPERTY(qreal level MEMBER m_level NOTIFY changed)

public:
    explicit Pane(QQuickItem *parent = nullptr);
    ~Pane() override;

Q_SIGNALS:
    void changed();

protected:
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override;

private:
    void meet(QQuickWindow *window);
    void drop();

    qreal m_time = 0;
    qreal m_level = 0;
    Painter *m_painter = nullptr;
    std::unique_ptr<Bridge> m_bridge;
};
