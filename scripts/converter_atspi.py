# SPDX-License-Identifier: Apache-2.0
"""Read the native AT-SPI tree inside converter_atspi.sh's private session."""
import subprocess
import time

from gi.repository import Gio, GLib


def call(bus, dest, path, interface, method, args=None):
    return bus.call_sync(dest, path, interface, method, args, None, 0, 2000).unpack()[0]


def tree(bus, dest="org.a11y.atspi.Registry", path="/org/a11y/atspi/accessible/root"):
    interface = "org.a11y.atspi.Accessible"
    name = call(bus, dest, path, "org.freedesktop.DBus.Properties", "Get",
                GLib.Variant("(ss)", (interface, "Name")))
    yield name, call(bus, dest, path, interface, "GetRole")
    for child, node in call(bus, dest, path, interface, "GetChildren"):
        yield from tree(bus, child or dest, node)


def main():
    session = Gio.bus_get_sync(Gio.BusType.SESSION)
    address = call(session, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress")
    flags = Gio.DBusConnectionFlags
    bus = Gio.DBusConnection.new_for_address_sync(
        address, flags.AUTHENTICATION_CLIENT | flags.MESSAGE_BUS_CONNECTION, None, None)
    controls = {"Temperature", "Conversion direction", "Celsius to Fahrenheit", "Fahrenheit to Celsius"}
    for keys, result in [((), "68.00 °F"), (("Tab", "Right"), "-6.67 °C"),
                         (("Left",), "68.00 °F")]:
        if keys:
            subprocess.run(["xdotool", "key", "--delay", "120", *keys], check=True)
        for _ in range(50):
            nodes = list(tree(bus))
            # ATSPI_ROLE_STATUS_BAR. Ignore the empty shell status bar.
            status = [name for name, role in nodes if role == 54 and name]
            if controls.issubset(name for name, _ in nodes) and status == [result]:
                print(result, "accessible")
                break
            time.sleep(0.1)
        else:
            raise RuntimeError(f"Expected accessible result {result}, found {nodes}")


if __name__ == "__main__":
    main()
