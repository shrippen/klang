#include "exposure.h"

#include <QtCore/QEvent>

void Exposure::itemChange(ItemChange change, const ItemChangeData &data)
{
    // The item meets its window, or leaves it.
    if (change == ItemSceneChange) {
        if (m_window) {
            m_window->removeEventFilter(this);
            disconnect(m_window, nullptr, this, nullptr);
        }
        m_window = data.window;
        if (m_window) {
            m_window->installEventFilter(this);
            connect(m_window, &QWindow::visibilityChanged, this, &Exposure::look);
        }
        // Looked at once the change is through.
        QMetaObject::invokeMethod(this, &Exposure::look, Qt::QueuedConnection);
    }
    QQuickItem::itemChange(change, data);
}

bool Exposure::eventFilter(QObject *, QEvent *event)
{
    if (event->type() == QEvent::Expose) {
        // The window knows it is exposed only once it has handled the event.
        QMetaObject::invokeMethod(this, &Exposure::look, Qt::QueuedConnection);
    }
    return false;
}

void Exposure::look()
{
    const bool exposed = klang_window_seen(window());
    if (exposed != m_exposed) {
        m_exposed = exposed;
        Q_EMIT exposedChanged();
    }
}
