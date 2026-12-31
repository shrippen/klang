import QtQuick
import "lang.js" as Lang

// What the displays are called, and their few words.
QtObject {
    readonly property string wave: Lang.t("Wellenform", "Waveform")
    readonly property string running: Lang.t("Laufende Wellenform", "Running waveform")
    readonly property string spectrum: Lang.t("Spektrum", "Spectrum")
    readonly property string spectrogram: Lang.t("Spektrogramm", "Spectrogram")
    readonly property string loudness: Lang.t("Lautheit", "Loudness")
    readonly property string vu: "VU"
    readonly property string oscilloscope: Lang.t("Oszilloskop", "Oscilloscope")
    readonly property string stereo: Lang.t("Stereofeld", "Stereo field")
    readonly property string night: Lang.t("Nachtstadt", "Night city")
    readonly property string mountains: Lang.t("Gebirge", "Mountains")
    readonly property string prism: Lang.t("Prisma", "Prism")
    readonly property string clock: Lang.t("Taktuhr", "Bar clock")
    readonly property string milkdrop: "Milkdrop"

    readonly property string now: Lang.t("jetzt", "now")
    readonly property string quiet: Lang.t("leise", "quiet")
    readonly property string loud: Lang.t("laut", "loud")
}
