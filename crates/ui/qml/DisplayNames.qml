import QtQuick
import "lang.js" as Lang

// What the displays are called, and their few words.
QtObject {
    readonly property string wave: Lang.t("Wellenform", "Waveform")
    readonly property string spectrum: Lang.t("Spektrum", "Spectrum")
    readonly property string spectrogram: Lang.t("Spektrogramm", "Spectrogram")
    readonly property string loudness: Lang.t("Lautheit", "Loudness")
    readonly property string vu: "VU"

    readonly property string now: Lang.t("jetzt", "now")
    readonly property string quiet: Lang.t("leise", "quiet")
    readonly property string loud: Lang.t("laut", "loud")
}
