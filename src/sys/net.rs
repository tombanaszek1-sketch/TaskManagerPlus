//! Physical network adapters with byte counters (GetIfTable2) and their IPv4 address.

use super::ffi::from_wide;
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetUnicastIpAddressTable, MIB_IF_TABLE2, MIB_UNICASTIPADDRESS_TABLE,
};
use windows::Win32::Networking::WinSock::AF_INET;

#[derive(Clone, Debug)]
pub struct AdapterCounters {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub wifi: bool,
    pub link_bps: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub connected: bool,
}

pub fn adapters() -> Vec<AdapterCounters> {
    const ETHERNET: u32 = 6;
    const WIFI: u32 = 71;
    let mut out = Vec::new();
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.0 != 0 || table.is_null() {
        return out;
    }
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    for row in rows {
        let flags = row.InterfaceAndOperStatusFlags._bitfield;
        let hardware = flags & 0x1 != 0;
        let filter = flags & 0x2 != 0;
        if !hardware || filter || (row.Type != ETHERNET && row.Type != WIFI) {
            continue;
        }
        let description = from_wide(&row.Description);
        if description.contains("Virtual") || description.contains("Hyper-V") || description.contains("Bluetooth") {
            continue;
        }
        out.push(AdapterCounters {
            index: row.InterfaceIndex,
            name: from_wide(&row.Alias),
            description,
            wifi: row.Type == WIFI,
            link_bps: row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed),
            rx_bytes: row.InOctets,
            tx_bytes: row.OutOctets,
            connected: row.OperStatus.0 == 1,
        });
    }
    unsafe { FreeMibTable(table.cast()) };
    out
}

/// IPv4 address per interface index.
pub fn ipv4_addresses() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut table: *mut MIB_UNICASTIPADDRESS_TABLE = std::ptr::null_mut();
    if unsafe { GetUnicastIpAddressTable(AF_INET, &mut table) }.0 != 0 || table.is_null() {
        return out;
    }
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    for row in rows {
        let a = unsafe { row.Address.Ipv4.sin_addr.S_un.S_addr }.to_ne_bytes();
        if a[0] == 169 && a[1] == 254 {
            continue;
        }
        out.push((row.InterfaceIndex, format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3])));
    }
    unsafe { FreeMibTable(table.cast()) };
    out
}
