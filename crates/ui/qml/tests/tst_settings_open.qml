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

        // The card asked for and what fills the window from it on, not all ten.
        function test_the_scroll_does_not_wait_for_every_card() {
            var t = open({ width: 1400, height: 900 }, "headphones")
            var settingsPage = page(t)
            tryVerify(function () { return settingsPage.toCard.running }, 30000)
            verify(there(t) < cardCount, "waited for all cards")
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

        // The card asked for and those above it are there with the call: the scroll to it then
        // does not come late, over what one is about to press.
        function test_the_way_to_a_card_asked_for_is_there_at_once_data() {
            return [
                { tag: "wide equalizer", width: 1400, show: "equalizer", titles: ["Bibliothek", "Equalizer"] },
                { tag: "wide headphones", width: 1400, show: "headphones", titles: ["Ausgabe", "Klang", "Kopfhörer"] },
                { tag: "narrow equalizer", width: 700, show: "equalizer",
                  titles: ["Bibliothek", "Ausgabe", "Klang", "Kopfhörer", "Equalizer"] }
            ]
        }
        function test_the_way_to_a_card_asked_for_is_there_at_once(data) {
            var t = open({ width: data.width, height: 900 }, data.show)
            var made = titles(t)
            var english = { Bibliothek: "Library", Ausgabe: "Output", Klang: "Sound", "Kopfhörer": "Headphones" }
            data.titles.forEach(function (title) {
                verify(made.indexOf(Lang.t(title, english[title] || title)) >= 0, title + " is not in " + made.join())
            })
            verify(made.length < cardCount, "all cards made inside openSettings")
        }

        // Where the cards in sight lie in the window.
        function inSight(t) {
            var found = {}
            cards(page(t).contentItem, []).forEach(function (card) {
                var at = card.mapToItem(null, 0, 0)
                if (at.y < t.window.height && at.y + card.height > 0) {
                    found[card.title] = at.x + "/" + at.y
                }
            })
            return found
        }
        function scrolled(t) {
            settings(t)
            var settingsPage = page(t)
            tryVerify(function () {
                var view = settingsPage.flickable
                return view.contentY > view.originY + 1 && !settingsPage.toCard.running
            }, 30000)
        }
        // Looks until all cards stand and have been laid out: `look` answers what must not change.
        function stays(t, look) {
            var seen = look()
            var left = 30
            tryVerify(function () {
                var now = look()
                for (var name in seen) {
                    if (seen[name] !== now[name]) {
                        fail(name + " moved from " + seen[name] + " to " + now[name])
                    }
                }
                seen = now
                if (there(t) === cardCount) {
                    left--
                }
                return left <= 0
            }, 30000)
        }

        function test_nothing_in_sight_moves_after_show_data() {
            var found = []
            var sizes = { wide: [1400, 900], narrow: [700, 900], tall: [1400, 1900] }
            for (var size in sizes) {
                ["equalizer", "headphones"].forEach(function (name) {
                    found.push({ tag: size + " " + name, width: sizes[size][0], height: sizes[size][1], show: name })
                })
            }
            return found
        }
        function test_nothing_in_sight_moves_after_show(data) {
            var t = open({ width: data.width, height: data.height }, data.show)
            scrolled(t)
            stays(t, function () { return inSight(t) })
        }

        // Klangzauber, opened while cards are still made, stays at its button.
        function test_the_popup_stays_while_the_others_come_data() {
            return [ { tag: "wide", width: 1400 }, { tag: "narrow", width: 700 } ]
        }
        function test_the_popup_stays_while_the_others_come(data) {
            var t = open({ width: data.width, height: 900 }, "equalizer")
            scrolled(t)
            var button = part(t, "openMagic")
            var popup = findChild(page(t), "magicPopup")
            mouseClick(button)
            tryCompare(popup, "opened", true)
            stays(t, function () {
                var at = button.mapToItem(null, 0, 0)
                var shown = popup.contentItem.mapToItem(null, 0, 0)
                return { button: at.x + "/" + at.y, popup: shown.x + "/" + shown.y }
            })
        }

        // Cards not made yet are left alone; one made later reads the page as it is then.
        function test_cards_not_made_yet() {
            failOnWarning(/TypeError/)
            var t = open({ width: 1400, height: 900 })
            t.app.settings = JSON.stringify({ "sound-of": { id: "another" } })
            compare(there(t), 0)
            settings(t)
            tryVerify(function () { return there(t) === cardCount }, 30000)
            var head = findChild(page(t), "headSection")
            compare(page(t).inSight, true)
            compare(head.shown, true)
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
