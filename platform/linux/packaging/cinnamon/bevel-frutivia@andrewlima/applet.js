// Bevel Frutivia for Cinnamon: a control applet, not a second bar.
//
// The bar itself is the Rust binary (bevel-linux, platform/linux in the
// bevel-frutivia repository): it paints the classic looks, reserves its
// strip with the EWMH strut Muffin honors, lists real programs and
// windows, and hosts the StatusNotifier tray. This applet only starts
// and stops that binary and picks its era, the way a person would from
// a terminal: bevel-linux --backend auto --era <look> --scale <n>.
//
// On Cinnamon's X11 session (Muffin) that is the X11 strut panel. On
// Cinnamon's experimental Wayland session the same command runs, and
// --backend auto falls back to XWayland while Muffin offers no
// zwlr_layer_shell_v1, saying so in its log.

const Applet = imports.ui.applet;
const Settings = imports.ui.settings;
const Gio = imports.gi.Gio;
const GLib = imports.gi.GLib;

class BevelFrutiviaApplet extends Applet.IconApplet {
    constructor(metadata, orientation, panelHeight, instanceId) {
        super(orientation, panelHeight, instanceId);
        this.set_applet_icon_symbolic_name('preferences-desktop-theme');
        this._process = null;
        this._settings = new Settings.AppletSettings(this, metadata.uuid, instanceId);
        this._settings.bindProperty(Settings.BindingDirection.IN, 'era', 'era', () => this._restartIfRunning());
        this._settings.bindProperty(Settings.BindingDirection.IN, 'scale', 'scale', () => this._restartIfRunning());
        this._settings.bindProperty(Settings.BindingDirection.IN, 'command', 'command', null);
        this._settings.bindProperty(Settings.BindingDirection.IN, 'monitor', 'monitor', () => this._restartIfRunning());
        this._updateTooltip();
    }

    _argv() {
        let argv = [this.command || 'bevel-linux', '--backend', 'auto',
                    '--era', this.era || 'win95', '--scale', this.scale ? String(this.scale) : 'auto'];
        if (this.monitor)
            argv.push('--monitor', this.monitor);
        return argv;
    }

    _updateTooltip() {
        this.set_applet_tooltip(this._process
            ? `Bevel Frutivia (${this.era}) is running — click to stop it`
            : `Bevel Frutivia (${this.era}) — click to start the classic taskbar`);
    }

    _start() {
        try {
            this._process = Gio.Subprocess.new(this._argv(), Gio.SubprocessFlags.NONE);
        } catch (e) {
            global.logError(`Bevel Frutivia: cannot start ${this._argv().join(' ')}: ${e}`);
            this._process = null;
        }
        this._updateTooltip();
    }

    _stop() {
        if (this._process) {
            this._process.force_exit();
            this._process = null;
        }
        this._updateTooltip();
    }

    _restartIfRunning() {
        if (this._process) {
            this._stop();
            // Give the old bar a moment to release its strip and tray
            // watcher role before the new one takes them.
            GLib.timeout_add(GLib.PRIORITY_DEFAULT, 400, () => {
                this._start();
                return GLib.SOURCE_REMOVE;
            });
        } else {
            this._updateTooltip();
        }
    }

    on_applet_clicked() {
        if (this._process)
            this._stop();
        else
            this._start();
    }

    on_applet_removed_from_panel() {
        this._stop();
        this._settings.finalize();
    }
}

function main(metadata, orientation, panelHeight, instanceId) {
    return new BevelFrutiviaApplet(metadata, orientation, panelHeight, instanceId);
}
