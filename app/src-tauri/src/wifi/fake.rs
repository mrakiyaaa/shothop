//! A fake phone network for the Wi-Fi tests: phones that advertise mDNS
//! services, accept or reject pairing, connect, and drop.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use super::parse::{CONNECT_SERVICE, MdnsService, PAIRING_SERVICE, PairOutput, split_host_port};
use super::{WifiAdb, WifiError};
use crate::adb::{Device, DeviceState, Transport};

/// Port the fake phones' first pairing screen uses.
pub const PAIR_PORT: u16 = 37099;
/// Port the fake phones listen on for connections at first.
pub const CONNECT_PORT: u16 = 41235;

#[derive(Debug, Clone)]
struct Phone {
    serialno: String,
    model: String,
    ip: String,
    port: u16,
    /// Wireless debugging on and the phone reachable.
    online: bool,
}

impl Phone {
    fn guid(&self) -> String {
        format!("adb-{}-AbCdEf", self.serialno)
    }
    fn address(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }
}

#[derive(Debug, Default)]
struct Net {
    phones: Vec<Phone>,
    /// Pairing screens open: address -> (instance name, secret, phone ip).
    pairing: HashMap<String, (String, String, String)>,
    /// Extra addresses that accept `adb connect` (cable-once phones): address -> model.
    connectable: HashMap<String, String>,
    /// USB phones: serial -> (model, Wi-Fi IP).
    usb: HashMap<String, (String, Option<String>)>,
    devices: Vec<Device>,
    serialno_override: HashMap<String, String>,
    fail_mdns: bool,
    fail_devices: bool,
    hide_connect: bool,
    auto_connect: bool,
    tcpip: HashSet<String>,
    /// IPs of phones that left the network.
    offline_ips: HashSet<String>,
    calls: Vec<String>,
}

/// The fake network. Clones share the same network.
#[derive(Debug, Clone, Default)]
pub struct FakeNet {
    inner: Arc<Mutex<Net>>,
}

fn wifi_device(serial: &str, model: &str) -> Device {
    Device {
        serial: serial.to_owned(),
        state: DeviceState::Device,
        transport: Transport::Wifi,
        model: Some(model.to_owned()),
        product: None,
    }
}

impl FakeNet {
    pub fn new() -> Self {
        Self::default()
    }

    fn net(&self) -> MutexGuard<'_, Net> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A phone with Wireless debugging on at `ip`, listening on [`CONNECT_PORT`].
    pub fn add_phone(&self, serialno: &str, model: &str, ip: &str) {
        self.net().phones.push(Phone {
            serialno: serialno.into(),
            model: model.into(),
            ip: ip.into(),
            port: CONNECT_PORT,
            online: true,
        });
    }

    /// A phone on USB, on Wi-Fi at `wifi_ip` if given.
    pub fn add_usb_phone(&self, serial: &str, model: &str, wifi_ip: Option<&str>) {
        let mut net = self.net();
        net.usb
            .insert(serial.into(), (model.into(), wifi_ip.map(str::to_owned)));
        net.devices.push(Device {
            transport: Transport::Usb,
            ..wifi_device(serial, model)
        });
    }

    /// Opens "Pair device with QR code" after scanning `name`/`password`.
    pub fn open_qr_pairing(&self, ip: &str, name: &str, password: &str) {
        self.net().pairing.insert(
            format!("{ip}:{PAIR_PORT}"),
            (name.into(), password.into(), ip.into()),
        );
    }

    /// Opens "Pair device with pairing code" showing `code`.
    pub fn open_code_pairing(&self, ip: &str, code: &str) {
        self.net().pairing.insert(
            format!("{ip}:{PAIR_PORT}"),
            (format!("adb-code-{ip}"), code.into(), ip.into()),
        );
    }

    pub fn make_connectable(&self, address: &str, model: &str) {
        self.net().connectable.insert(address.into(), model.into());
    }

    pub fn fail_mdns(&self, fail: bool) {
        self.net().fail_mdns = fail;
    }

    pub fn fail_devices(&self, fail: bool) {
        self.net().fail_devices = fail;
    }

    pub fn hide_connect_service(&self, hide: bool) {
        self.net().hide_connect = hide;
    }

    pub fn auto_connect_on_pair(&self, on: bool) {
        self.net().auto_connect = on;
    }

    pub fn set_serialno(&self, serial: &str, value: &str) {
        self.net()
            .serialno_override
            .insert(serial.into(), value.into());
    }

    /// The phone at `ip` leaves the network: its connections drop.
    pub fn drop_phone(&self, ip: &str) {
        let mut net = self.net();
        net.offline_ips.insert(ip.into());
        for p in net.phones.iter_mut().filter(|p| p.ip == ip) {
            p.online = false;
        }
        let guids: Vec<String> = net
            .phones
            .iter()
            .filter(|p| p.ip == ip)
            .map(Phone::guid)
            .collect();
        net.devices.retain(|d| {
            let host = split_host_port(&d.serial).is_some_and(|(h, _)| h == ip);
            let guid = guids.iter().any(|g| d.serial.starts_with(g.as_str()));
            !(host || guid)
        });
    }

    /// The phone at `ip` is back, listening on `port` (cable-once phones keep their port).
    pub fn phone_back(&self, ip: &str, port: u16) {
        let mut net = self.net();
        net.offline_ips.remove(ip);
        for p in net.phones.iter_mut().filter(|p| p.ip == ip) {
            p.online = true;
            p.port = port;
        }
    }

    /// Unplugs the USB phone `serial`.
    pub fn unplug(&self, serial: &str) {
        self.net().devices.retain(|d| d.serial != serial);
    }

    pub fn device_serials(&self) -> Vec<String> {
        self.net()
            .devices
            .iter()
            .map(|d| d.serial.clone())
            .collect()
    }

    pub fn calls(&self) -> Vec<String> {
        self.net().calls.clone()
    }

    pub fn clear_calls(&self) {
        self.net().calls.clear();
    }

    fn log(&self, call: String) {
        self.net().calls.push(call);
    }
}

impl WifiAdb for FakeNet {
    async fn mdns_services(&self) -> Result<Vec<MdnsService>, WifiError> {
        self.log("mdns services".into());
        let net = self.net();
        if net.fail_mdns {
            return Err(WifiError::Adb("mdns failed".into()));
        }
        let mut out: Vec<MdnsService> = net
            .pairing
            .iter()
            .map(|(address, (name, _, _))| MdnsService {
                instance: name.clone(),
                service: PAIRING_SERVICE.into(),
                address: address.clone(),
            })
            .collect();
        if !net.hide_connect {
            out.extend(net.phones.iter().filter(|p| p.online).map(|p| MdnsService {
                instance: p.guid(),
                service: CONNECT_SERVICE.into(),
                address: p.address(),
            }));
        }
        Ok(out)
    }

    async fn pair(&self, address: &str, code: &str) -> Result<PairOutput, WifiError> {
        self.log(format!("pair {address} {code}"));
        let mut net = self.net();
        let Some((_, secret, ip)) = net.pairing.get(address).cloned() else {
            return Ok(PairOutput::Failed("error: protocol fault".into()));
        };
        if secret != code {
            return Ok(PairOutput::WrongCode);
        }
        net.pairing.remove(address);
        let phone = net.phones.iter().find(|p| p.ip == ip).cloned();
        let guid = phone.as_ref().map(Phone::guid);
        if net.auto_connect
            && let Some(p) = phone
        {
            let serial = format!("{}._adb-tls-connect._tcp", p.guid());
            net.devices.push(wifi_device(&serial, &p.model));
        }
        Ok(PairOutput::Paired { guid })
    }

    async fn connect(&self, address: &str) -> Result<(), WifiError> {
        self.log(format!("connect {address}"));
        let mut net = self.net();
        let model = net
            .phones
            .iter()
            .find(|p| p.online && p.address() == address)
            .map(|p| p.model.clone())
            .or_else(|| {
                let online =
                    split_host_port(address).is_some_and(|(h, _)| !net.offline_ips.contains(h));
                net.connectable.get(address).filter(|_| online).cloned()
            });
        match model {
            Some(model) => {
                if !net.devices.iter().any(|d| d.serial == address) {
                    net.devices.push(wifi_device(address, &model));
                }
                Ok(())
            }
            None => Err(WifiError::Message(format!(
                "failed to connect to '{address}': Connection timed out"
            ))),
        }
    }

    async fn disconnect(&self, serial: Option<&str>) -> Result<(), WifiError> {
        self.log(
            format!("disconnect {}", serial.unwrap_or(""))
                .trim_end()
                .to_owned(),
        );
        let mut net = self.net();
        let before = net.devices.len();
        match serial {
            Some(s) => net.devices.retain(|d| d.serial != s),
            None => net.devices.retain(|d| d.transport != Transport::Wifi),
        }
        if serial.is_some() && net.devices.len() == before {
            return Err(WifiError::Adb("error: no such device".into()));
        }
        Ok(())
    }

    async fn tcpip(&self, serial: &str, port: u16) -> Result<(), WifiError> {
        self.log(format!("tcpip {serial} {port}"));
        let mut net = self.net();
        let Some((model, ip)) = net.usb.get(serial).cloned() else {
            return Err(WifiError::Adb("error: device not found".into()));
        };
        if let Some(ip) = ip {
            net.connectable.insert(format!("{ip}:{port}"), model);
        }
        net.tcpip.insert(serial.into());
        Ok(())
    }

    async fn usb(&self, serial: &str) -> Result<(), WifiError> {
        self.log(format!("usb {serial}"));
        let mut net = self.net();
        net.tcpip.remove(serial);
        Ok(())
    }

    async fn shell(&self, serial: &str, script: &str) -> Result<String, WifiError> {
        self.log(format!("shell {serial} {script}"));
        let net = self.net();
        if !net.devices.iter().any(|d| d.serial == serial) {
            return Err(WifiError::Adb(format!(
                "error: device '{serial}' not found"
            )));
        }
        if script.contains("getprop ro.serialno") {
            if let Some(v) = net.serialno_override.get(serial) {
                return Ok(format!("{v}\n"));
            }
            let host = split_host_port(serial).map(|(h, _)| h.to_owned());
            let id = net
                .phones
                .iter()
                .find(|p| Some(&p.ip) == host.as_ref() || serial.starts_with(&p.guid()))
                .map(|p| p.serialno.clone())
                .or_else(|| net.usb.contains_key(serial).then(|| serial.to_owned()))
                .or_else(|| {
                    // A cable-once phone over Wi-Fi reports its USB serial.
                    net.usb
                        .iter()
                        .find(|(_, (_, ip))| ip.is_some() && ip.as_ref() == host.as_ref())
                        .map(|(usb_serial, _)| usb_serial.clone())
                })
                .unwrap_or_default();
            return Ok(format!("{id}\n"));
        }
        let ip = net.usb.get(serial).and_then(|(_, ip)| ip.clone());
        if script.starts_with("ip -f inet addr show wlan0") {
            return Ok(match ip {
                Some(ip) => format!(
                    "30: wlan0: <UP> mtu 1500\n    inet {ip}/24 brd 192.168.1.255 scope global wlan0\n"
                ),
                None => "Device \"wlan0\" does not exist.\n".into(),
            });
        }
        if script.starts_with("ip route") {
            return Ok(String::new());
        }
        Ok(String::new())
    }

    async fn devices(&self) -> Result<Vec<Device>, WifiError> {
        self.log("devices".into());
        let net = self.net();
        if net.fail_devices {
            return Err(WifiError::Adb("devices failed".into()));
        }
        Ok(net.devices.clone())
    }
}
