#include "preset_folder.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QPointer>
#include <QtCore/QThreadPool>

namespace {
// The same layouts as in stage.rs and stage/folder.rs.
struct Utf8 { const char *data; size_t len; };
struct Count { int32_t presets; bool exists, cut; };
} // namespace

extern "C" {
Count klang_preset_count(const Utf8 *folder);
}

void PresetFolder::setFolder(const QString &folder)
{
    if (folder == m_folder) {
        return;
    }
    m_folder = folder;
    m_status = Looking;
    Q_EMIT changed();

    const QPointer<PresetFolder> self(this);
    QThreadPool::globalInstance()->start([self, asked = ++m_asked, bytes = folder.toUtf8()] {
        const Utf8 text{ bytes.constData(), size_t(bytes.size()) };
        const Count count = klang_preset_count(&text);
        // back on the window's thread, where the item may be gone
        QMetaObject::invokeMethod(qApp, [self, asked, count] {
            if (!self || self->m_asked != asked) {
                return;
            }
            self->m_status = !count.exists ? NoFolder : count.presets == 0 ? Empty : Presets;
            self->m_presets = count.presets;
            self->m_cut = count.cut;
            Q_EMIT self->changed();
        }, Qt::QueuedConnection);
    });
}
