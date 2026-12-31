#include "exposure.h"

#include <QtCore/QEvent>

void Exposure::itemChange(ItemChange change, const ItemChangeData &data)
{
    // The item meets its window, or leaves it.
    if (change == ItemSceneChange) {
        if (window()) {
            window()->removeEventFilter(this);
            disconnect(window(), nullptr, this, nullptr);
        }
        if (data.window) {
            data.window->installEventFilter(this);
            connect(data.window, &QWindow::visibilityChanged, this, &Exposure::look);
        }
        // The new window is this item's only after this call.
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
