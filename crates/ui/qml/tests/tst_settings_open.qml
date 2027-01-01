import QtQuick
import QtTest
import "../lang.js" as Lang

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

        function titles(t) {
            return cards(page(t).contentItem, []).map(function (card) { return card.title })
        }
        // The card titles in the order they are made.
        function arrivals(t) {
            var order = titles(t)
            tryVerify(function () {
                titles(t).forEach(function (title) {
                    if (order.indexOf(title) < 0) {
                        order.push(title)
                    }
                })
                return order.length === cardCount
            }, 30000)
            return order
        }

        // Nothing is built inside the call; the top of both columns comes first.
        function test_the_top_of_both_columns_comes_first() {
            var t = open({ width: 1400, height: 900 })
            compare(there(t), 0, "cards made inside openSettings")
            var top = arrivals(t).slice(0, 2).sort()
            compare(top, [Lang.t("Ausgabe", "Output"), Lang.t("Bibliothek", "Library")].sort())
        }

        // The equalizer lies higher than the headphones: it comes first.
        function test_the_cards_come_from_the_top() {
            var order = arrivals(open({ width: 1400, height: 900 }))
            verify(order.indexOf("Equalizer") < order.indexOf(Lang.t("Kopfhörer", "Headphones")), order.join())
        }

        // The card asked for and those its place hangs on, not its whole screen.
        function test_the_scroll_waits_for_the_cards_above_only() {
            var t = open({ width: 1400, height: 900 }, "headphones")
            var settingsPage = page(t)
            tryVerify(function () { return settingsPage.toCard.running }, 30000)
            // Bibliothek beside them; Ausgabe, Klang and Kopfhörer above and at the place.
            verify(there(t) <= 5, "waited for " + there(t) + " cards")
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
