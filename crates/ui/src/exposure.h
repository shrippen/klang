// Whether somebody can see a window. Qt Quick's `Window.visibility` alone misses a window
// minimized under Wayland, where Qt then only calls it unexposed, and QML cannot ask that.
#pragma once

#include <QtCore/QPointer>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

// Covered counts where the system says so: under Wayland a covered window gets no more frame
// callbacks, and Qt then calls it unexposed.
inline bool klang_window_seen(const QQuickWindow *window)
{
    return window && window->isExposed() && window->visibility() != QWindow::Hidden
        && window->visibility() != QWindow::Minimized;
}

// The same for QML: an item that says whether its window is seen.
class Exposure : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(bool exposed READ exposed NOTIFY exposedChanged)

public:
    using QQuickItem::QQuickItem;

    bool exposed() const { return m_exposed; }

Q_SIGNALS:
    void exposedChanged();

protected:
    void itemChange(ItemChange change, const ItemChangeData &data) override;
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void look();

    // The window listened to: `window()` names the new one by the time a change is told.
    QPointer<QQuickWindow> m_window;
    bool m_exposed = false;
};
