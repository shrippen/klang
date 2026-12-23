import QtQuick
import QtQuick.Shapes

// Runa's arms, on the same 600 by 620 board as she is, in front of the counter: forearms
// resting on it, or the right one up at the shelf behind her.
Item {
    id: arms

    /** The right arm is up, taking a record down. */
    property bool reaching: false

    readonly property color skin: "#c8875c"
    readonly property color skinShade: "#a5623f"
    readonly property color wool: "#cf9628"
    readonly property color woolShade: "#a06f18"
    readonly property color woolDeep: "#7d5413"

    width: 600
    height: 620
    // Resting, they lie on the counter's top, not over its edge.
    readonly property int rest: -8

    component Board: Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
    }

    // Her left arm (on our left) lies across the counter.
    Board {
        transform: Translate { y: arms.rest }
        ThekeInk { tone: arms.wool; d: "M160 452 C146 476 138 500 144 520 C150 536 170 540 190 536 L262 524 L256 496 L198 498 L208 450 Z" }
        ThekeInk { tone: arms.woolShade; d: "M144 520 C150 536 170 540 190 536 L262 524 L260 514 L188 520 C168 522 152 520 144 508 Z" }
        ThekeInk { tone: arms.woolDeep; d: "M246 495 L262 493 L270 523 L254 527 Z" }
        ThekeInk { line: 3; tone: arms.woolDeep; d: "M205 462 L199 497 L248 496" }
        ThekeInk { tone: arms.skin; d: "M261 498 Q282 494 298 502 L316 510 Q320 516 312 517 L296 514 Q306 520 300 524 L284 520 Q288 526 280 527 L268 522 Z" }
        ThekeInk { line: 1.6; tone: arms.skinShade; d: "M286 511 L300 516 M278 516 L288 521 M280 500 Q288 506 296 508" }
    }
    Board {
        visible: !arms.reaching
        transform: Translate { y: arms.rest }
        ThekeInk { tone: arms.wool; d: "M444 452 C458 476 466 500 460 520 C454 536 434 540 414 536 L342 524 L348 496 L406 498 L396 450 Z" }
        ThekeInk { tone: arms.woolShade; d: "M460 520 C466 500 458 476 444 452 L434 462 C446 486 448 504 438 516 L414 520 L344 514 L342 524 L414 536 C434 540 454 536 460 520 Z" }
        ThekeInk { tone: arms.woolDeep; d: "M358 495 L342 493 L334 523 L350 527 Z" }
        ThekeInk { line: 3; tone: arms.woolDeep; d: "M399 462 L405 497 L356 496" }
        ThekeInk { tone: arms.skin; d: "M343 498 Q322 494 306 502 L288 510 Q284 516 292 517 L308 514 Q298 520 304 524 L320 520 Q316 526 324 527 L336 522 Z" }
        ThekeInk { line: 1.6; tone: arms.skinShade; d: "M318 511 L304 516 M326 516 L316 521 M324 500 Q316 506 308 508" }
    }
    Board {
        visible: arms.reaching
        ThekeInk { tone: arms.wool; d: "M398 440 C420 430 444 440 452 456 L508 420 Q522 408 514 392 L492 300 L466 306 L482 396 L444 420 C432 408 414 402 398 412 Z" }
        ThekeInk { tone: arms.woolShade; d: "M452 456 L508 420 Q522 408 514 392 L492 300 L484 302 L500 394 Q502 406 492 412 L444 442 Z" }
        ThekeInk { tone: arms.woolDeep; d: "M463 298 L494 290 L498 308 L468 314 Z" }
        ThekeInk { tone: arms.skin; d: "M466 299 L464 270 Q464 262 470 263 L473 280 L474 252 Q478 246 482 252 L482 278 L486 250 Q491 244 494 251 L491 278 L498 258 Q504 255 504 262 L494 294 Z" }
    }
}
