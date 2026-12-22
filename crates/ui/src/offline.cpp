// The one piece of C++: Qt offers no other way to say what QML may load. See offline.rs.

#include <QtNetwork/QNetworkAccessManager>
#include <QtNetwork/QNetworkRequest>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlNetworkAccessManagerFactory>

namespace {

// Answers what lies on this machine or in the address itself; anything else fails at once.
class Offline : public QNetworkAccessManager
{
public:
    using QNetworkAccessManager::QNetworkAccessManager;

protected:
    QNetworkReply *createRequest(Operation operation, const QNetworkRequest &asked, QIODevice *body) override
    {
        const QString scheme = asked.url().scheme();
        const bool here = scheme == u"file" || scheme == u"qrc" || scheme == u"data";
        if (here) {
            return QNetworkAccessManager::createRequest(operation, asked, body);
        }

        // An address without a scheme: Qt answers with an error and asks nobody.
        QNetworkRequest nowhere(asked);
        nowhere.setUrl(QUrl());
        return QNetworkAccessManager::createRequest(operation, nowhere, body);
    }
};

class Factory : public QQmlNetworkAccessManagerFactory
{
public:
    QNetworkAccessManager *create(QObject *parent) override { return new Offline(parent); }
};

} // namespace

extern "C" void klang_keep_offline(QQmlApplicationEngine *engine)
{
    // The engine does not own it and may outlive any scope here.
    static Factory factory;
    engine->setNetworkAccessManagerFactory(&factory);
}
