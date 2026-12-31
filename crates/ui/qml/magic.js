.pragma library
.import "lang.js" as Lang

// Klangzauber's sounds as the window names them; `id` as the setting `dsp.magic` has it.
var VARIANTS = [
    { id: "room", de: "Zimmer", en: "Room",
      saysDe: "Kurz und warm, wie in einem kleinen Raum.", saysEn: "Short and warm, like a small room." },
    { id: "hall", de: "Konzertsaal", en: "Concert hall",
      saysDe: "Weiter Nachhall hinter klarem Klang.", saysEn: "A wide tail behind a clear sound." },
    { id: "old-record", de: "Alte Platte", en: "Old record",
      saysDe: "Schmal, warm und leicht angezerrt.", saysEn: "Narrow, warm and a little worn." },
    { id: "dream", de: "Traum", en: "Dream",
      saysDe: "Weit und schwebend, mit langem Hall.", saysEn: "Wide and floating, with a long tail." }
]
/** Where a variant's amount starts, as `MagicSettings` has it. */
var AMOUNT = 0.5

/** The variant `dsp.magic` has chosen; null while off. */
function chosen(dsp) {
    var id = dsp.magic ? dsp.magic.variant : null
    return VARIANTS.find(function (v) { return v.id === id }) || null
}

/** The setting that keeps the amount of the variant `id`. */
function key(id) { return "dsp.magic." + id }

/** The amount, 0 to 1, the variant `id` keeps. */
function amount(dsp, id) {
    var kept = dsp.magic ? dsp.magic[id] : undefined
    return typeof kept === "number" ? Math.min(1, Math.max(0, kept)) : AMOUNT
}

/** "Klangzauber: Zimmer" while one is heard, else "". */
function said(dsp) {
    var variant = chosen(dsp)
    if (!variant || amount(dsp, variant.id) <= 0) {
        return ""
    }
    return Lang.t("Klangzauber: " + variant.de, "Sound magic: " + variant.en)
}
