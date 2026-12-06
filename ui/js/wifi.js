// ThorBro UI – the Thor over Wi-Fi (wifi.rs / adb.rs in Rust): a dialog behind the "Wi-Fi" button
// next to the connection pill. "Switch to Wi-Fi" while the Thor is on USB (adb tcpip), or pair
// with the code from Android's "Wireless debugging". The address is remembered and reconnected
// by the device poll; with the Thor on USB and Wi-Fi, USB is used.
"use strict";

/** Opens the Wi-Fi dialog. */
async function openWifi() {
  const remembered = await invoke("wifi_address").catch(() => null); // → commands::wifi_address
  await modal((box, close) => {
    const usb = S.connected && !S.wireless;
    box.append(el(`<div class="modal-head"><h2>Use the Thor over Wi-Fi</h2>
      <p class="dim">Files, Saves, Status and Stream then work without the cable. PC and Thor must be in the same network.</p></div>`));
    const body = el(`<div class="modal-body wifi">
      <p class="wifi-now"></p>
      <section><h3>Switch to Wi-Fi</h3>
        <p class="dim">While the Thor is plugged in. Works until the Thor restarts; then plug it in once and switch again.</p>
        <button id="wifi-switch" class="primary">Switch to Wi-Fi</button></section>
      <section><h3>Pair with code</h3>
        <p class="dim">On the Thor: Settings, Developer options, Wireless debugging, “Pair device with pairing code”.</p>
        <div class="wifi-form">
          <input id="wifi-pair-addr" placeholder="Pairing address, like 192.168.1.5:37123" aria-label="Pairing address">
          <input id="wifi-code" placeholder="6-digit code" inputmode="numeric" maxlength="6" aria-label="Pairing code">
          <input id="wifi-connect-addr" placeholder="IP address & port on the Wireless debugging screen" aria-label="Address to connect">
          <button id="wifi-pair">Pair and connect</button>
        </div></section>
      <section><h3>Connect to an address</h3>
        <div class="wifi-form"><input id="wifi-addr" placeholder="192.168.1.5:5555" aria-label="Address"><button id="wifi-connect">Connect</button></div></section>
      <p class="dim wifi-status" aria-live="polite"></p>
    </div>`);
    box.append(body);
    const foot = el(`<div class="modal-foot"><button id="wifi-forget" class="hidden">Forget Wi-Fi</button><span style="flex:1"></span><button id="wifi-close">Close</button></div>`);
    box.append(foot);
    const status = (text) => { $(".wifi-status", body).textContent = text; };
    $(".wifi-now", body).textContent = remembered
      ? `Remembered: ${remembered}. ThorBro connects to it by itself when no cable is plugged in.`
      : "Right now ThorBro only uses USB.";
    $("#wifi-forget", foot).classList.toggle("hidden", !remembered);
    $("#wifi-switch", body).disabled = !usb;
    if (!usb) $("#wifi-switch", body).title = "Plug the Thor in with USB first";
    const run = async (button, label, work) => {
      button.disabled = true;
      status(label);
      try {
        const address = await work();
        toast(`Connected over Wi-Fi: ${address}`);
        pollDevice(true);
        close(address);
      } catch (e) {
        status(String(e));
        button.disabled = false;
      }
    };
    $("#wifi-switch", body).onclick = (e) => run(e.target, "Switching … (the Thor's connection restarts)", () => invoke("wifi_switch")); // → commands::wifi_switch
    $("#wifi-pair", body).onclick = (e) => run(e.target, "Pairing …", () => invoke("wifi_pair", { // → commands::wifi_pair
      pairAddress: $("#wifi-pair-addr", body).value, code: $("#wifi-code", body).value, connectAddress: $("#wifi-connect-addr", body).value,
    }));
    $("#wifi-connect", body).onclick = (e) => run(e.target, "Connecting …", () => invoke("wifi_connect", { address: $("#wifi-addr", body).value })); // → commands::wifi_connect
    $("#wifi-forget", foot).onclick = async () => {
      await invoke("wifi_forget").catch((e) => toast(String(e), true)); // → commands::wifi_forget
      toast("Wi-Fi forgotten. ThorBro uses USB only.");
      pollDevice(true);
      close(null);
    };
    $("#wifi-close", foot).onclick = () => close(null);
  });
}

$("#btn-wifi").onclick = openWifi;
