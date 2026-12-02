use super::util::string_from_wide;
use crate::{engine::process::RPC, protocol::Result};
use std::{
    mem::{offset_of, size_of},
    net::Ipv4Addr,
    path::Path,
    ptr::null,
};
use windows_sys::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_INSUFFICIENT_BUFFER, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, GetExtendedTcpTable, ICMP_ECHO_REPLY, IP_ADAPTER_ADDRESSES_LH,
        IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    },
    Networking::WinSock::{AF_INET, SOCKADDR_IN},
};

pub(super) fn published_port(record: &Path, service_pid: u32) -> Result<Option<u16>> {
    let value = match std::fs::read_to_string(record) {
        Ok(value) => value,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(RPC),
    };
    let Some((pid, port)) = value.trim_end().split_once(' ') else {
        return Ok(None);
    };
    let Some(port) = port.parse::<u16>().ok().filter(|p| *p >= 35888) else {
        return Ok(None);
    };
    if service_pid == 0 || pid.parse() != Ok(service_pid) {
        return Ok(None);
    }
    Ok(owns_loopback_listener(port, service_pid)?.then_some(port))
}

fn owns_loopback_listener(port: u16, pid: u32) -> Result<bool> {
    let mut size = 4096u32;
    for _ in 0..3 {
        let mut words = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
        let table = words.as_mut_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        let result = unsafe {
            GetExtendedTcpTable(
                table.cast(),
                &mut size,
                0,
                AF_INET.into(),
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if result != 0 {
            return Err(RPC);
        }
        let count = words[0] as usize;
        let capacity = (std::mem::size_of_val(&words[..])
            - offset_of!(MIB_TCPTABLE_OWNER_PID, table))
            / size_of::<MIB_TCPROW_OWNER_PID>();
        if count > capacity {
            return Err(RPC);
        }
        let rows = unsafe {
            std::slice::from_raw_parts(
                std::ptr::addr_of!((*table).table).cast::<MIB_TCPROW_OWNER_PID>(),
                count,
            )
        };
        let mut owned = false;
        for row in rows {
            let ip = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
            if u16::from_be(row.dwLocalPort as u16) == port
                && (ip == Ipv4Addr::LOCALHOST || ip.is_unspecified())
            {
                if row.dwOwningPid != pid || ip != Ipv4Addr::LOCALHOST {
                    return Ok(false);
                }
                owned = true;
            }
        }
        return Ok(owned);
    }
    Err(RPC)
}

pub fn tun_has_ip(name: &str, ip: Ipv4Addr) -> bool {
    let mut size = 16 * 1024;
    for _ in 0..3 {
        let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let result = unsafe {
            GetAdaptersAddresses(
                AF_INET as u32,
                GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER,
                null(),
                first,
                &mut size,
            )
        };
        if result == ERROR_BUFFER_OVERFLOW {
            continue;
        }
        if result != 0 {
            return false;
        }
        let mut adapter = first;
        while !adapter.is_null() {
            unsafe {
                if string_from_wide((*adapter).FriendlyName) == name {
                    let mut unicast = (*adapter).FirstUnicastAddress;
                    while !unicast.is_null() {
                        let socket = (*unicast).Address.lpSockaddr;
                        if !socket.is_null() && (*socket).sa_family == AF_INET {
                            let value = (*(socket.cast::<SOCKADDR_IN>())).sin_addr.S_un.S_addr;
                            if Ipv4Addr::from(value.to_ne_bytes()) == ip {
                                return true;
                            }
                        }
                        unicast = (*unicast).Next;
                    }
                }
                adapter = (*adapter).Next;
            }
        }
        return false;
    }
    false
}

pub fn ping(ip: Ipv4Addr) -> Option<u32> {
    let handle = unsafe { IcmpCreateFile() };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let data = b"Rela";
    let mut buffer = vec![0usize; (size_of::<ICMP_ECHO_REPLY>() + 16).div_ceil(size_of::<usize>())];
    let count = unsafe {
        IcmpSendEcho(
            handle,
            u32::from_ne_bytes(ip.octets()),
            data.as_ptr().cast(),
            data.len() as u16,
            null(),
            buffer.as_mut_ptr().cast(),
            (buffer.len() * size_of::<usize>()) as u32,
            1200,
        )
    };
    unsafe {
        IcmpCloseHandle(handle);
    }
    if count == 0 {
        return None;
    }
    let reply = unsafe { &*buffer.as_ptr().cast::<ICMP_ECHO_REPLY>() };
    (reply.Status == 0).then_some(reply.RoundTripTime)
}
