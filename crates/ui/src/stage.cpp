// What Qt is told before it starts: the items, and Vulkan for them.
#include "exposure.h"
#include "globe_item.h"
#include "milkdrop_item.h"
#include "preset_folder.h"
#include "train_ride.h"

#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGRendererInterface>

extern "C" void klang_stage_register(int vulkan)
{
    if (vulkan) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Vulkan);
    }
    qmlRegisterType<Exposure>("org.shrippen.klang.stage", 1, 0, "Exposure");
    qmlRegisterType<GlobeItem>("org.shrippen.klang.stage", 1, 0, "GlobeView");
    qmlRegisterType<TrainRide>("org.shrippen.klang.stage", 1, 0, "TrainRide");
    qmlRegisterType<MilkdropItem>("org.shrippen.klang.stage", 1, 0, "MilkdropItem");
    qmlRegisterType<PresetFolder>("org.shrippen.klang.stage", 1, 0, "PresetFolder");
}
