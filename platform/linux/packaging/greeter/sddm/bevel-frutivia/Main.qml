/*
 * Bevel Frutivia — SDDM greeter theme (lot 4, front B, 2026-12-16).
 *
 * The XP / Vista / 7 logon dresses for SDDM, drawn with gradients and shapes
 * only: no Microsoft asset, no generic AI-made picture. The era is chosen in
 * theme.conf (`era=xp|vista|7`, default 7).
 *
 * Authentication is SDDM's, always: this theme only shows the user list and
 * the password field SDDM's documented theme API gives it, and hands the
 * typed password straight to `sddm.login(...)`, which talks to PAM. Nothing
 * here stores, logs or sends a password anywhere else. Installing the theme
 * is the user's own step (see ../README.md); Bevel Frutivia never writes to
 * /usr itself.
 *
 * Status: EXPECTED — written against SDDM's documented QML theme API
 * (userModel, sessionModel, sddm.login/powerOff/reboot/suspend,
 * keyboard.capsLock, config.* from theme.conf); not yet run under a real
 * SDDM in this lot. Test with: sddm-greeter --test-mode --theme <this folder>
 * (or sddm-greeter-qt6 on newer builds).
 */

import QtQuick
import QtQuick.Controls

Rectangle {
    id: root
    width: 1920
    height: 1080

    readonly property string era: (config.era !== undefined && config.era !== "") ? config.era : "7"
    readonly property bool xp: era === "xp"
    readonly property bool vista: era === "vista"

    property int userIndex: userModel.lastIndex
    property string userName: userModel.lastUser
    property int sessionIndex: sessionModel.lastIndex
    property string message: ""

    // ---- backdrop, drawn by code per era ----------------------------------
    gradient: Gradient {
        GradientStop { position: 0.0; color: root.xp ? "#5a7edc" : (root.vista ? "#1d4e5e" : "#2e6da8") }
        GradientStop { position: 1.0; color: root.xp ? "#245edb" : (root.vista ? "#0a1e2a" : "#7fb2d9") }
    }

    // XP's dark bands and orange rules.
    Rectangle { visible: root.xp; anchors.top: parent.top; width: parent.width; height: parent.height / 8; color: "#00309c" }
    Rectangle { visible: root.xp; anchors.bottom: parent.bottom; width: parent.width; height: parent.height / 8; color: "#00309c" }
    Rectangle { visible: root.xp; y: parent.height / 8; width: parent.width; height: 2; color: "#e5974c" }
    Rectangle { visible: root.xp; y: parent.height - parent.height / 8 - 2; width: parent.width; height: 2; color: "#e5974c" }
    // XP's divider between "welcome" and the tiles.
    Rectangle {
        visible: root.xp
        x: parent.width * 0.46; y: parent.height / 8 + 36
        width: 1; height: parent.height * 0.75 - 72
        color: "#59ffffff"
    }
    Text {
        visible: root.xp
        anchors.right: parent.horizontalCenter
        anchors.rightMargin: parent.width * 0.04 + 36
        anchors.verticalCenter: parent.verticalCenter
        text: "welcome"
        color: "white"
        font.pixelSize: 64
        font.italic: true
        font.family: "Franklin Gothic Medium, Liberation Sans, sans-serif"
        style: Text.Raised; styleColor: "#0a2470"
    }

    // Vista's aurora bands / 7's bokeh rings, soft shapes only.
    Repeater {
        model: root.xp ? 0 : 5
        Rectangle {
            x: root.width * [0.18, 0.82, 0.70, 0.26, 0.90][index] - width / 2
            y: root.height * [0.30, 0.22, 0.68, 0.76, 0.82][index] - height / 2
            width: height
            height: [92, 68, 116, 56, 44][index] * (root.vista ? 1.6 : 1)
            radius: height / 2
            color: "transparent"
            border.color: root.vista ? "#2e7fc4b5" : "#40ffffff"
            border.width: 2
            rotation: root.vista ? -18 : 0
        }
    }

    // ---- clock (the glass looks) -------------------------------------------
    Column {
        visible: !root.xp
        anchors.top: parent.top; anchors.left: parent.left
        anchors.margins: 36
        Text {
            id: clockText
            color: "white"; font.pixelSize: 44
            style: Text.Raised; styleColor: "#10203a"
        }
        Text {
            id: dateText
            color: "#e4eef8"; font.pixelSize: 18
        }
        Timer {
            interval: 1000; running: true; repeat: true; triggeredOnStart: true
            onTriggered: {
                var now = new Date()
                clockText.text = Qt.formatTime(now, "hh:mm")
                dateText.text = Qt.formatDate(now, "dddd, d MMMM")
            }
        }
    }

    // ---- the user tiles -----------------------------------------------------
    // XP: a column right of the divider. Vista/7: centred, the chosen user
    // large with the password field under the name (the real screens' shape).
    ListView {
        id: userList
        model: userModel
        orientation: root.xp ? ListView.Vertical : ListView.Horizontal
        spacing: 12
        width: root.xp ? 480 : Math.min(count * 252, root.width - 96)
        height: root.xp ? Math.min(count * 116, root.height * 0.7) : 300
        x: root.xp ? root.width * 0.46 + 54 : (root.width - width) / 2
        y: root.xp ? (root.height - height) / 2 : root.height * 0.30
        currentIndex: root.userIndex
        clip: true

        delegate: Item {
            width: root.xp ? 480 : 240
            height: root.xp ? 104 : 300
            readonly property bool chosen: index === root.userIndex

            Rectangle {
                anchors.fill: parent
                radius: root.xp ? 6 : 10
                color: parent.chosen ? "#38ffffff" : "transparent"
                border.color: parent.chosen ? "#bfd2f2" : "transparent"
                border.width: 1
            }
            // The account picture SDDM gives (the user's own, from AccountsService
            // / ~/.face); the neutral silhouette is drawn when there is none.
            Item {
                id: picture
                width: root.xp ? 84 : 128
                height: width
                x: root.xp ? 12 : (parent.width - width) / 2
                y: root.xp ? (parent.height - height) / 2 : 10
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0; color: "#8fb6d9" }
                        GradientStop { position: 1; color: "#4a6fa5" }
                    }
                    border.color: root.xp ? "white" : "#dce9f5"
                    border.width: root.xp ? 2 : 6
                    // Silhouette: head and shoulders.
                    Rectangle {
                        width: parent.width * 0.4; height: width; radius: width / 2
                        x: (parent.width - width) / 2; y: parent.height * 0.18
                        color: "#e8eef4"
                    }
                    Rectangle {
                        width: parent.width * 0.72; height: parent.height * 0.38
                        radius: width / 2
                        x: (parent.width - width) / 2; y: parent.height * 0.62
                        color: "#e8eef4"
                    }
                }
                Image {
                    anchors.fill: parent
                    source: model.icon !== undefined ? model.icon : ""
                    fillMode: Image.PreserveAspectCrop
                    visible: status === Image.Ready
                }
            }
            Text {
                x: root.xp ? 116 : 8
                y: root.xp ? 22 : 152
                width: parent.width - x - 8
                horizontalAlignment: root.xp ? Text.AlignLeft : Text.AlignHCenter
                text: model.realName !== "" ? model.realName : model.name
                color: "white"
                font.pixelSize: root.xp ? 28 : 30
                font.family: root.xp ? "Franklin Gothic Medium, Liberation Sans, sans-serif" : "Segoe UI, Liberation Sans, sans-serif"
                style: Text.Raised; styleColor: "#0a2470"
                elide: Text.ElideRight
            }
            Text {
                visible: model.needsPassword === false
                x: root.xp ? 116 : 8
                y: root.xp ? 58 : 190
                width: parent.width - x - 8
                horizontalAlignment: root.xp ? Text.AlignLeft : Text.AlignHCenter
                text: "No password"
                color: "#d6e2f7"; font.pixelSize: 16
            }
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    root.userIndex = index
                    root.userName = model.name
                    passwordField.forceActiveFocus()
                }
            }
        }
    }

    // ---- password + sign in -------------------------------------------------
    // The field SDDM's API expects: what is typed goes to sddm.login() and
    // nowhere else. Enter signs in, as the real screens did.
    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.xp ? root.height * 0.78 : root.height * 0.30 + 316
        spacing: 10

        TextField {
            id: passwordField
            width: 320; height: 40
            anchors.horizontalCenter: parent.horizontalCenter
            echoMode: TextInput.Password
            placeholderText: "Password"
            font.pixelSize: 18
            color: "#10203a"
            background: Rectangle {
                radius: root.xp ? 4 : 8
                color: "#f2f6fb"
                border.color: passwordField.activeFocus ? "#7fb2d9" : "#9db3c8"
                border.width: 1
            }
            onAccepted: root.signIn()
            Keys.onEscapePressed: passwordField.text = ""
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: keyboard.capsLock
            text: "Caps Lock is on"
            color: "#ffe1a8"; font.pixelSize: 15
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: root.message !== ""
            text: root.message
            color: "#ffd2c4"; font.pixelSize: 16
            style: Text.Raised; styleColor: "#10203a"
        }
        Button {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 160; height: 38
            text: root.xp ? "Log On" : "Sign in"
            font.pixelSize: 17
            onClicked: root.signIn()
            background: Rectangle {
                radius: root.xp ? 4 : 8
                gradient: Gradient {
                    GradientStop { position: 0; color: parent.parent.hovered ? "#5b8fd6" : "#3d6fb4" }
                    GradientStop { position: 1; color: "#2a5290" }
                }
                border.color: "#cfe2f2"; border.width: 1
            }
            contentItem: Text {
                text: parent.text; color: "white"; font: parent.font
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
            }
        }
        // The session (desktop) selector, small, as SDDM themes carry it.
        ComboBox {
            id: sessionBox
            anchors.horizontalCenter: parent.horizontalCenter
            width: 240; height: 32
            model: sessionModel
            textRole: "name"
            currentIndex: root.sessionIndex
            font.pixelSize: 15
            onActivated: root.sessionIndex = index
        }
    }

    function signIn() {
        root.message = ""
        // SDDM + PAM do the authentication; the password goes only there.
        sddm.login(root.userName, passwordField.text, root.sessionIndex)
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.message = "The user name or password is incorrect."
            passwordField.text = ""
            passwordField.forceActiveFocus()
        }
        function onLoginSucceeded() { root.message = "" }
    }

    // ---- power, bottom corners ----------------------------------------------
    Row {
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        anchors.margins: 36
        spacing: 14
        // XP's red "Turn off computer"; the glass looks' labelled buttons.
        Button {
            width: root.xp ? 250 : 150; height: 44
            text: root.xp ? "Turn off computer" : "Shut down"
            font.pixelSize: 17
            visible: sddm.canPowerOff
            onClicked: sddm.powerOff()
            background: Rectangle {
                radius: 8
                gradient: Gradient {
                    GradientStop { position: 0; color: parent.parent.hovered ? "#d96a55" : "#c7503c" }
                    GradientStop { position: 1; color: "#9e3524" }
                }
                border.color: "#f0b9ac"; border.width: 1
            }
            contentItem: Text {
                text: parent.text; color: "white"; font: parent.font
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
            }
        }
        Button {
            width: 130; height: 44
            text: "Restart"
            font.pixelSize: 17
            visible: sddm.canReboot
            onClicked: sddm.reboot()
            background: Rectangle {
                radius: 8; color: parent.parent.hovered ? "#59ffffff" : "#38ffffff"
                border.color: "#cfe2f2"; border.width: 1
            }
            contentItem: Text {
                text: parent.text; color: "white"; font: parent.font
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
            }
        }
        Button {
            width: 130; height: 44
            text: "Sleep"
            font.pixelSize: 17
            visible: sddm.canSuspend
            onClicked: sddm.suspend()
            background: Rectangle {
                radius: 8; color: parent.parent.hovered ? "#59ffffff" : "#38ffffff"
                border.color: "#cfe2f2"; border.width: 1
            }
            contentItem: Text {
                text: parent.text; color: "white"; font: parent.font
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
            }
        }
    }

    // The look's name at the bottom centre, as Vista/7 signed their logon.
    Text {
        visible: !root.xp
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 30
        text: root.vista ? "Windows Vista" : "Windows 7"
        color: "#e4eef8"; font.pixelSize: 17
        style: Text.Raised; styleColor: "#10203a"
    }
    Text {
        visible: root.xp
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 36
        text: "After you log on, you can add or change accounts."
        color: "#b9cbef"; font.pixelSize: 16
    }

    Component.onCompleted: passwordField.forceActiveFocus()
}
