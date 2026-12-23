import QtQuick
import QtQuick.Shapes
import Kante

// Runa, about fifty, from the chest up: dark hair with a grey strand, mustard jumper,
// headphones round her neck, a thin cyan line at her temple. Drawn on a 600 by 620 board in
// flat cut planes. Her arms on the counter are ThekeArms.
Item {
    id: runa

    enum Pose { Rest, Listen, Reach }

    property int pose: ThekeRuna.Pose.Rest
    property bool blinking: false
    property bool mouthOpen: false
    /** How far the head is down in a nod, in board units. */
    property real nod: 0

    readonly property color skin: "#c8875c"
    readonly property color skinShade: "#a5623f"
    readonly property color skinDeep: "#874a31"
    readonly property color skinLight: "#dca074"
    readonly property color hair: "#241519"
    readonly property color hairLight: "#43272c"
    readonly property color grey: "#b7aaa3"
    readonly property color wool: "#cf9628"
    readonly property color woolShade: "#a06f18"
    readonly property color woolDeep: "#7d5413"
    readonly property color woolLight: "#e3b243"
    readonly property color black: "#171110"
    readonly property color iron: "#3a302d"
    readonly property color lip: "#8c3a33"
    readonly property color eye: "#1d1114"
    readonly property color wire: KanteStyle.stageLabelColor("cyan")

    width: 600
    height: 620

    component Board: Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
    }

    // The hair behind the shoulders moves with the head.
    Board {
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { tone: runa.hair; d: "M222 232 C212 150 248 106 304 104 C366 102 398 154 390 232 L388 300 L380 336 L358 344 L342 300 L262 300 L246 346 L224 336 L214 290 Z" }
        ThekeInk { tone: runa.hairLight; d: "M366 140 C390 176 392 212 388 260 L386 306 L378 334 L366 338 C378 290 378 230 366 196 Z" }
    }

    // Body and neck.
    Board {
        ThekeInk { tone: runa.wool; d: "M142 620 L158 456 C170 410 208 382 266 362 L300 372 L336 362 C396 382 434 410 446 456 L462 620 Z" }
        ThekeInk { tone: runa.woolShade; d: "M336 362 C396 382 434 410 446 456 L462 620 L398 620 L392 472 C386 434 370 400 336 362 Z" }
        ThekeInk { tone: runa.woolLight; d: "M266 362 C222 378 186 398 170 430 C200 416 236 410 262 390 Z" }
        ThekeInk { tone: runa.woolDeep; d: "M208 446 C220 468 224 486 220 500 L206 500 Z M392 446 C380 468 378 486 382 500 L396 500 Z" }
        ThekeInk { line: 3; tone: runa.woolDeep; d: "M208 440 C222 470 222 492 218 512 M392 440 C378 470 378 492 384 512" }
        // Neck, with the chin's shadow.
        ThekeInk { tone: runa.skin; d: "M272 296 L270 362 Q300 392 332 362 L330 296 Z" }
        ThekeInk { tone: runa.skinShade; d: "M272 298 L330 298 L330 330 Q312 354 286 340 L272 322 Z" }
        // The collar, ribbed.
        ThekeInk { tone: runa.woolShade; d: "M266 344 Q300 388 336 344 L350 360 Q302 420 252 360 Z" }
        ThekeInk { line: 2; tone: runa.woolDeep; d: "M265 367 L272 356 M278 381 L284 368 M293 389 L296 375 M309 389 L307 375 M324 382 L318 369 M337 367 L330 356" }
    }

    // The head.
    Board {
        id: head
        property real tilt: runa.pose === ThekeRuna.Pose.Listen ? -7 : runa.pose === ThekeRuna.Pose.Reach ? 6 : 0
        Behavior on tilt { NumberAnimation { duration: KanteStyle.durationSlow; easing.type: Easing.OutCubic } }
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]

        // Ear and hoop.
        ThekeInk { tone: runa.skinShade; d: "M362 224 Q382 218 380 244 Q378 266 360 268 Z" }
        ThekeInk { line: 2.5; tone: KanteStyle.stageLabelColor("yellow"); d: "M370 263 a7 9 0 1 0 1 0" }
        // Face: jaw and cheek as planes.
        ThekeInk { tone: runa.skin; d: "M236 188 C240 148 266 132 300 132 C340 132 364 156 366 198 L364 248 L356 282 L334 310 L312 326 Q301 330 290 326 L266 310 L244 280 L236 244 Z" }
        ThekeInk { tone: runa.skinShade; d: "M366 198 L364 248 L356 282 L334 310 L312 326 L324 304 L342 276 L348 244 L342 206 L330 170 Z" }
        ThekeInk { tone: runa.skinLight; d: "M244 248 L262 254 L272 264 L254 266 L244 260 Z M290 180 L304 182 L302 208 L294 210 Z M290 314 L312 314 L302 321 Z" }

        // Brows, one a little higher: she has seen it before.
        ThekeInk { line: 5; tone: runa.hair; d: "M250 214 Q264 207 285 212" }
        ThekeInk { line: 5; tone: runa.hair; d: "M316 209 Q334 201 350 210" }

        // Nose.
        ThekeInk { tone: runa.skinShade; d: "M304 222 L309 252 L316 265 L305 272 L301 266 L307 262 Z" }
        ThekeInk { line: 2.5; tone: runa.skinDeep; d: "M289 267 Q294 274 302 272 Q308 275 314 268" }
        // The lines of fifty years: beside the mouth, under and beside the eyes.
        ThekeInk { line: 1.8; tone: runa.skinDeep; d: "M281 272 Q273 280 272 291 M322 272 Q332 279 331 289 M255 243 Q267 249 280 244 M321 244 Q333 249 346 242 M246 231 L239 228 M246 237 L239 239 M354 229 L360 226 M354 235 L361 237" }
    }

    // Eyes: open, or closed while she blinks.
    Board {
        visible: !runa.blinking
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { tone: "#e6d8c8"; d: "M253 232 Q267 222 283 232 Q268 241 253 232 Z M319 231 Q333 221 349 230 Q334 240 319 231 Z" }
        ThekeInk { tone: runa.eye; d: "M262 231 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 M328 230 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0" }
        ThekeInk { tone: "#fff4e2"; d: "M269 228 a1.8 1.8 0 1 0 3.6 0 a1.8 1.8 0 1 0 -3.6 0 M335 227 a1.8 1.8 0 1 0 3.6 0 a1.8 1.8 0 1 0 -3.6 0" }
        // Heavy lids: calm, a bit amused.
        ThekeInk { line: 4; tone: runa.eye; d: "M251 233 Q266 223 284 231 M318 230 Q334 221 351 229" }
    }
    Board {
        visible: runa.blinking
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { line: 4; tone: runa.eye; d: "M253 232 Q267 239 283 232 M319 231 Q333 238 349 230" }
    }

    // Mouth: a wry closed line, the right corner up; open while she talks.
    Board {
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { tone: runa.mouthOpen ? runa.eye : "transparent"; d: "M282 290 Q302 292 322 287 Q306 308 282 290 Z" }
        ThekeInk { tone: runa.lip; d: "M277 291 Q290 283 299 287 Q309 281 327 282 Q311 292 300 291 Q289 292 277 291 Z" }
        ThekeInk { tone: runa.lip; d: runa.mouthOpen ? "M283 296 Q302 306 318 295 Q308 314 297 312 Q288 309 283 296 Z" : "M282 293 Q300 297 322 286 Q313 303 299 303 Q288 302 282 293 Z" }
        ThekeInk { line: 2; tone: runa.skinDeep; d: "M326 284 Q331 281 332 276" }
    }

    // Hair in front, the grey strand, the wire at her temple.
    Board {
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { tone: runa.hair; d: "M230 236 C224 158 256 112 314 114 C360 116 378 156 372 214 L362 226 C360 194 350 174 334 162 C316 188 280 204 248 206 L242 246 L240 290 L228 306 Z" }
        ThekeInk { tone: runa.hairLight; d: "M250 156 C270 128 296 120 322 120 C300 134 276 150 254 180 Z" }
        ThekeInk { tone: runa.grey; d: "M318 119 C310 146 284 178 244 198 L243 193 C274 172 300 146 309 117 Z" }
        ThekeInk { line: 1.6; tone: runa.grey; d: "M334 122 C324 154 292 192 248 204" }
        ThekeInk { line: 2; tone: runa.hairLight; d: "M238 208 Q232 252 236 298 M366 150 Q374 184 366 214" }
        ThekeInk { line: 2.5; tone: runa.wire; d: "M362 184 L354 196 L354 214 L360 222 M354 204 L346 204" }
        ThekeInk { tone: runa.wire; d: "M343 204 a3.5 3.5 0 1 0 7 0 a3.5 3.5 0 1 0 -7 0" }
    }

    // The lamp catches her from above, the neon sign from the side.
    Board {
        ThekeInk { line: 2.5; tone: "#99ffd58a"; d: "M164 448 C178 408 214 382 262 366 M338 366 C370 374 392 386 408 398" }
        ThekeInk { line: 2.5; tone: Qt.alpha(runa.wire, 0.55); d: "M428 412 C440 426 446 440 448 456 L462 596" }
    }
    Board {
        transform: [
            Rotation { origin.x: 300; origin.y: 350; angle: head.tilt },
            Translate { y: runa.nod }
        ]
        ThekeInk { line: 2.5; tone: "#88ffd58a"; d: "M230 170 C242 128 270 110 306 108" }
        ThekeInk { line: 2.5; tone: Qt.alpha(runa.wire, 0.6); d: "M366 128 C388 154 394 186 390 232 L388 296 L380 332" }
    }

    // Headphones round her neck.
    Board {
        ThekeInk { line: 8; tone: runa.black; d: "M262 342 C250 376 264 396 300 398 C336 396 350 376 340 342" }
        ThekeInk { line: 2; tone: runa.iron; d: "M264 346 C256 374 268 391 300 393 C332 391 344 374 338 346" }
        ThekeInk { line: 6; tone: runa.iron; d: "M258 368 L252 384 M344 368 L350 384" }
        // The cups lie on her chest, cushions inward.
        ThekeInk { tone: runa.black; d: "M236 378 C250 372 268 384 268 402 C268 420 252 434 240 428 C228 422 222 384 236 378 Z M366 378 C352 372 334 384 334 402 C334 420 350 434 362 428 C374 422 380 384 366 378 Z" }
        ThekeInk { tone: runa.iron; d: "M254 384 C266 392 267 418 252 428 C260 414 262 396 254 384 Z M348 384 C336 392 335 418 350 428 C342 414 340 396 348 384 Z" }
        ThekeInk { line: 2.5; tone: runa.woolLight; d: "M232 396 Q232 386 240 382" }
        ThekeInk { tone: runa.wire; d: "M237 408 a3.5 3.5 0 1 0 7 0 a3.5 3.5 0 1 0 -7 0" }
    }
}
