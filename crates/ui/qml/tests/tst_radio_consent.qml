import QtQuick
import QtTest

// The explanation before the first request to Radio Browser: the button says yes.
Item {
    id: root
    width: 600
    height: 400

    TestCase {
        name: "RadioConsent"
        when: windowShown

        property Component fakeMaker: Qt.createComponent(Qt.resolvedUrl("FakeApp.qml"))
        property Component maker: Qt.createComponent(Qt.resolvedUrl("../RadioConsent.qml"))

        SignalSpy { id: agreed; signalName: "agreed" }

        function test_agreeing_sets_the_setting_then_tells() {
            var app = createTemporaryObject(fakeMaker, root)
            var consent = createTemporaryObject(maker, root, { app: app, width: root.width })
            verify(consent, maker.errorString())
            agreed.target = consent
            agreed.clear()

            compare(app.count("setSetting"), 0)
            var text = findChild(consent, "radioConsentText").text
            verify(text.indexOf("Radio Browser") >= 0 && text.indexOf("IP") >= 0, text)

            mouseClick(findChild(consent, "radioConsentAgree"))
            compare(app.calls.map(function (c) { return c.kind + " " + c.args }), ["setSetting radio-browser,true"])
            compare(agreed.count, 1)
        }
    }
}
