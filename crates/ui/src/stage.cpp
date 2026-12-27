// What Qt is told before it starts: the items, and Vulkan for them.
#include "train_ride.h"

#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>

extern "C" void klang_stage_register(int vulkan)
{
    if (vulkan) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Vulkan);
    }
    qmlRegisterType<TrainRide>("org.shrippen.klang.stage", 1, 0, "TrainRide");
}
