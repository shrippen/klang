// Milkdrop as a QML item: what it is told of the song and the choice of presets, and what it
// says of them. What it shows is drawn in Rust (stage/milk.rs).
#pragma once

#include "vulkan_item.h"

struct Dancer; // stage/milk.rs

class MilkdropItem : public VulkanItem
{
    Q_OBJECT
    // The folder with the presets.
    Q_PROPERTY(QString folder MEMBER m_folder NOTIFY changed)
    // The id of the song heard, and seconds into it.
    Q_PROPERTY(QString song MEMBER m_song NOTIFY changed)
    Q_PROPERTY(qreal position MEMBER m_position NOTIFY changed)
    // `KlangApp.grid` and `KlangApp.samples`.
    Q_PROPERTY(QString grid MEMBER m_grid NOTIFY changed)
    Q_PROPERTY(QString samples MEMBER m_samples NOTIFY sampled)
    // What a station names as running; a new one is as a new song. "" for songs.
    Q_PROPERTY(QString title MEMBER m_title NOTIFY changed)
    // Of the song, 0..1; -1 unknown.
    Q_PROPERTY(qreal energy MEMBER m_energy NOTIFY changed)
    // A song or a station is heard.
    Q_PROPERTY(bool live MEMBER m_live NOTIFY changed)
    // The preset stays.
    Q_PROPERTY(bool held MEMBER m_held NOTIFY changed)
    // Flashes are slowed down.
    Q_PROPERTY(bool damped MEMBER m_damped NOTIFY changed)
    // Grows when presets arrive: the folder is looked through anew.
    Q_PROPERTY(int stocked MEMBER m_stocked NOTIFY changed)
    // A JSON list of preset fingerprints.
    Q_PROPERTY(QString favorites MEMBER m_favorites NOTIFY changed)
    Q_PROPERTY(bool onlyFavorites MEMBER m_onlyFavorites NOTIFY changed)
    // The preset another window chose: this one shows it and chooses nothing; "" none.
    Q_PROPERTY(QString follow MEMBER m_follow NOTIFY changed)
    // Another item of the window chooses: this one only shows the picture.
    Q_PROPERTY(bool mute MEMBER m_mute NOTIFY changed)
    // `follow` where that preset is not there or does not load; "" else.
    Q_PROPERTY(QString missing READ missing NOTIFY stateChanged)
    Q_PROPERTY(MilkdropItem::Status status READ status NOTIFY stateChanged)
    // Found in the folder; `cut`: it holds too much to look at all of it.
    Q_PROPERTY(int presets READ presets NOTIFY stateChanged)
    Q_PROPERTY(bool cut READ cut NOTIFY stateChanged)
    // The path and name of the preset shown.
    Q_PROPERTY(QString preset READ preset NOTIFY stateChanged)
    Q_PROPERTY(QString presetName READ presetName NOTIFY stateChanged)
    // Of the preset shown: the name of its content, what a favorite is kept by.
    Q_PROPERTY(QString fingerprint READ fingerprint NOTIFY stateChanged)
    // Only favorites are wanted and the folder holds none: all of it plays.
    Q_PROPERTY(bool noFavorite READ noFavorite NOTIFY stateChanged)
    // Paused on a black picture.
    Q_PROPERTY(bool dark READ dark NOTIFY stateChanged)
    // Pictures are being drawn: the samples are wanted.
    Q_PROPERTY(bool drawing READ drawing NOTIFY stateChanged)

public:
    // The same numbers as in stage/dance.rs.
    enum Status { Scanning, NoFolder, Empty, Loading, Shown, Failed, Resting };
    Q_ENUM(Status)

    explicit MilkdropItem(QQuickItem *parent = nullptr);
    ~MilkdropItem() override;

    Status status() const { return m_status; }
    int presets() const { return m_presets; }
    bool cut() const { return m_cut; }
    QString preset() const { return m_preset; }
    QString presetName() const;
    QString fingerprint() const { return m_fingerprint; }
    bool noFavorite() const { return m_noFavorite; }
    bool dark() const { return m_dark; }
    QString missing() const { return m_missing; }
    bool drawing() const { return m_drawing; }

    Q_INVOKABLE void next();
    Q_INVOKABLE void previous();

Q_SIGNALS:
    void changed();
    void sampled();

protected:
    Drawn draw(const Device &device, const QSize &size, float refresh) override;
    void rest() override;
    void blank() override;

private:
    void meetWindow(QQuickWindow *window);
    void tell();
    void hear();
    void wish(int which);
    void take();
    void setDrawing(bool drawing);
    void wakeOthers();
    // Every one there is, on the GUI thread.
    static QList<MilkdropItem *> &items();

    Dancer *m_dancer;
    QString m_folder, m_song, m_grid, m_samples, m_favorites, m_follow, m_title, m_preset, m_missing, m_fingerprint;
    qreal m_position = 0, m_energy = -1;
    bool m_live = false, m_held = false, m_damped = false, m_onlyFavorites = false, m_mute = false;
    bool m_dark = false, m_cut = false, m_drawing = false, m_presented = false,
         m_noFavorite = false;
    int m_presets = 0, m_stocked = 0;
    Status m_status = Resting;
    QMetaObject::Connection m_swap;
};
