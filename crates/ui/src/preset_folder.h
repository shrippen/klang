// What a folder of presets holds, as a QML item of the settings: looked through in Rust
// (stage/folder.rs) on a thread of the pool.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>

class PresetFolder : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString folder READ folder WRITE setFolder NOTIFY changed)
    Q_PROPERTY(PresetFolder::Status status READ status NOTIFY changed)
    // Found in it; `cut`: it holds too much to look at all of it.
    Q_PROPERTY(int presets READ presets NOTIFY changed)
    Q_PROPERTY(bool cut READ cut NOTIFY changed)

public:
    enum Status { Looking, NoFolder, Empty, Presets };
    Q_ENUM(Status)

    using QObject::QObject;

    QString folder() const { return m_folder; }
    Status status() const { return m_status; }
    int presets() const { return m_presets; }
    bool cut() const { return m_cut; }
    void setFolder(const QString &folder);

Q_SIGNALS:
    void changed();

private:
    QString m_folder;
    Status m_status = Looking;
    // The number of the last look: older answers are dropped.
    int m_presets = 0, m_asked = 0;
    bool m_cut = false;
};
