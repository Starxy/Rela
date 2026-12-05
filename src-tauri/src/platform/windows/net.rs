use super::util::string_from_wide;
use crate::{engine::process::RPC, protocol::Result};
use std::{mem::size_of, net::Ipv4Addr, path::Path, ptr::null};
use windows_sys::Win32::{
    Foundation::{ERROR_BUFFER_OVERFLOW, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, ICMP_ECHO_REPLY, IP_ADAPTER_ADDRESSES_LH, IcmpCloseHandle,
        IcmpCreateFile, IcmpSendEcho,
    },
    Networking::WinSock::{AF_INET, SOCKADDR_IN},
};

pub(super) const PIPE_PREFIX: &str = r"\\.\pipe\Starxy.Rela.";

pub(super) fn published_pipe(record: &Path, service_pid: u32) -> Result<Option<String>> {
    let value = match std::fs::read_to_string(record) {
        Ok(value) => value,
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
            ) =>
        {
            return Ok(None);
        }
        Err(_) => return Err(RPC),
    };
    let Some((pid, pipe)) = value.trim_end().split_once(' ') else {
        return Ok(None);
    };
    if service_pid == 0 || pid.parse() != Ok(service_pid) {
        return Ok(None);
    }
    let valid = pipe
        .strip_prefix(PIPE_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(['\\', '/', '\0']));
    Ok(valid.then(|| pipe.to_owned()))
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
    let mut buffer =
        vec![0usize; (size_of::<ICMP_ECHO_REPLY>() + data.len() + 64).div_ceil(size_of::<usize>())];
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
