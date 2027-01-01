import QtQuick
import QtTest

// Opening the settings from the window: the page comes at once, its cards one after another,
// and no card that shows moves again.
Item {
    id: root
    width: 1400
    height: 900

    ShellCase {
        name: "SettingsOpen"
        host: root

        // The page's cards and the quit key, as far as they are made.
        function cards(item, found) {
            if (item.settingGroup === true) {
                found.push(item)
                return found
            }
            var kids = item.children || []
            for (var i = 0; i < kids.length; i++) {
                cards(kids[i], found)
            }
            return found
        }
        function places(page) {
            var found = {}
            cards(page.contentItem, []).forEach(function (card) {
                var at = card.mapToItem(page.flickable.contentItem, 0, 0)
                found[card.title] = at.x + "/" + at.y
            })
            return found
        }
        readonly property int cardCount: 10

        function open(props, show) {
            var t = start("jetzt", props)
            wait(100)
            t.window.openSettings(show)
            return t
        }
        function there(t) {
            return cards(page(t).contentItem, []).length
        }

        function test_opening_makes_no_card_before_the_first_frame() {
            var t = open({ width: 1400, height: 900 })
            compare(there(t), 0, "cards made inside openSettings")
            tryVerify(function () { return there(t) === cardCount }, 30000)
        }

        function test_no_card_moves_while_the_others_come_data() {
            return [ { tag: "wide", width: 1400 }, { tag: "narrow", width: 700 } ]
        }
        function test_no_card_moves_while_the_others_come(data) {
            var t = open({ width: data.width, height: 900 })
            settings(t)
            var seen = {}
            tryVerify(function () {
                var now = places(page(t))
                for (var title in now) {
                    if (seen[title] !== undefined && seen[title] !== now[title]) {
                        fail(title + " moved from " + seen[title] + " to " + now[title])
                    }
                    seen[title] = now[title]
                }
                return Object.keys(now).length === cardCount
            }, 30000)
        }

        // Asked for before the card is there: scrolled to it once it is.
        function test_a_card_asked_for_is_scrolled_to_data() {
            return [ { tag: "equalizer", title: "Equalizer" },
                     { tag: "headphones", title: "headphoneCard" } ]
        }
        function test_a_card_asked_for_is_scrolled_to(data) {
            var t = open({ width: 1400, height: 900 }, data.tag)
            tryVerify(function () { return there(t) === cardCount }, 30000)
            var card = cards(page(t).contentItem, []).filter(function (c) {
                return c.title === data.title || c.objectName === data.title
            })[0]
            verify(card, data.title)
            var view = page(t).flickable
            tryVerify(function () {
                var top = card.mapToItem(view.contentItem, 0, 0).y
                var end = view.originY + view.contentHeight - view.height
                return view.contentY > view.originY && Math.abs(view.contentY - Math.min(top, end)) < 1
            }, 10000, "not scrolled to " + data.tag + ": " + view.contentY)
        }
    }
}
