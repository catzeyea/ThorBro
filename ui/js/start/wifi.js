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
      <p class="dim">PC and Thor must be on the same Wi-Fi. Pick what you want to do:</p></div>`));
    const body = el(`<div class="modal-body wifi">
      <p class="wifi-now"></p>
      <section><h3>A. Only send files (easiest)</h3>
        <p class="dim">No cable and no USB debugging. Needs the ThorBro app on the Thor.</p>
        <button id="wifi-send" class="primary">Send files over Wi-Fi …</button></section>
      <section><h3>B. Use everything over Wi-Fi (Files, Saves, Stream)</h3>
        <p class="dim">This sets up Android's wireless debugging. Choose one way:</p>
        <h4>B1. With the cable (quickest)</h4>
        <ol class="dim wifi-steps"><li>Plug the Thor in with the USB cable.</li><li>Press the button below.</li><li>Unplug the cable.</li></ol>
        <p class="dim">It lasts until the Thor restarts. Then do it again.</p>
        <button id="wifi-switch">Switch to Wi-Fi</button>
        <h4>B2. Without a cable (pairing)</h4>
        <ol class="dim wifi-steps">
          <li>On the Thor: Settings, Developer options, turn on “Wireless debugging”.</li>
          <li>Tap “Pair device with pairing code”. The Thor shows an address (like 192.168.1.5:37123) and a 6-digit code. Type both here:</li>
        </ol>
        <div class="wifi-form">
          <input id="wifi-pair-addr" placeholder="192.168.1.5:37123" aria-label="Pairing address">
          <input id="wifi-code" placeholder="6-digit code" inputmode="numeric" maxlength="6" aria-label="Pairing code">
        </div>
        <ol class="dim wifi-steps" start="3">
          <li>Close the pairing window on the Thor. On the “Wireless debugging” screen you see “IP address &amp; port”. Type it here:</li>
        </ol>
        <div class="wifi-form">
          <input id="wifi-connect-addr" placeholder="192.168.1.5:41234" aria-label="Address to connect">
          <button id="wifi-pair">Pair and connect</button>
        </div></section>
      <details class="wifi-more"><summary>I already know the address</summary>
        <div class="wifi-form"><input id="wifi-addr" placeholder="192.168.1.5:5555" aria-label="Address"><button id="wifi-connect">Connect</button></div></details>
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
    $("#wifi-send", body).onclick = () => { close(null); openLanSend(); }; // lansend.js
    $("#wifi-switch", body).disabled = !usb;
    if (!usb) $("#wifi-switch", body).title = "Plug the Thor in with the USB cable first";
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
  }, { wide: true });
}

$("#btn-wifi").onclick = openWifi;
