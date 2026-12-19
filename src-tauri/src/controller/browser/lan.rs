use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct Network {
    pub ip: Ipv4Addr,
    pub mask: u32,
}
impl Network {
    pub fn allows(&self, peer: Ipv4Addr) -> bool {
        #[cfg(test)]
        if self.ip.is_loopback() {
            return peer == self.ip;
        }
        self.ip.is_private()
            && peer.is_private()
            && self.mask != 0
            && self.mask.leading_ones() == self.mask.count_ones()
            && ((u32::from(peer) ^ u32::from(self.ip)) & self.mask) == 0
    }
}
#[cfg(all(windows, not(test)))]
pub(super) fn list() -> Vec<Network> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    let mut bytes = 0;
    // The table is a DWORD count followed by DWORD-aligned IPv4 rows.
    // Keep the backing buffer aligned, and check the returned count.
    unsafe {
        GetIpAddrTable(std::ptr::null_mut(), &mut bytes, 0);
        if !(size_of::<MIB_IPADDRTABLE>()..=1048576).contains(&(bytes as usize)) {
            return vec![];
        }
        let mut buf = vec![0u32; (bytes as usize).div_ceil(4)];
        if GetIpAddrTable(buf.as_mut_ptr().cast(), &mut bytes, 0) != 0 {
            return vec![];
        }
        let count = buf[0] as usize;
        if count > (buf.len() - 1) * 4 / size_of::<MIB_IPADDRROW_XP>() {
            return vec![];
        }
        let rows =
            std::slice::from_raw_parts(buf.as_ptr().add(1).cast::<MIB_IPADDRROW_XP>(), count);
        rows.iter()
            .filter(|row| {
                u32::from(row.wType) & (MIB_IPADDR_DISCONNECTED | MIB_IPADDR_DELETED) == 0
            })
            .map(|row| Network {
                ip: Ipv4Addr::from(row.dwAddr.to_ne_bytes()),
                mask: u32::from_be(row.dwMask),
            })
            .filter(|n| n.allows(n.ip) && n.mask.leading_ones() >= 8 && n.mask.leading_ones() < 32)
            .collect()
    }
}
#[cfg(any(not(windows), test))]
pub(super) fn list() -> Vec<Network> {
    #[cfg(test)]
    return vec![Network {
        ip: Ipv4Addr::LOCALHOST,
        mask: 0xff000000,
    }];
    #[cfg(not(test))]
    vec![]
}
