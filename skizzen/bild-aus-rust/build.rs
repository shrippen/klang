use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("bild").qml_file("src/main.qml"))
        .qt_module("Quick")
        .cpp_file("src/pane.h")
        .cpp_file("src/pane.cpp")
        .build();
}
