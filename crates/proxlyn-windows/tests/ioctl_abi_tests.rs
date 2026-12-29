//! ABI verification and integration tests for `proxlyn-windows`.
//!
//! Verifies:
//! - Exact Windows SDK IOCTL command codes matching `mstcpip.h`.
//! - Binary memory layout, 40-byte size, 8-byte alignment, and exact field offsets of `ProxlynRedirectContextRaw`.
//! - Roundtrip serialization and deserialization between raw bytes and ABI structs.
//! - Conversion between raw driver context and safe `ProxlynRedirectContext`.
//! - Integration with `proxlyn_core::identity::DestinationIdentity` and `ApplicationIdentity`.
//! - In-memory mock testability via `RedirectContextSource` and `MockRedirectContextSource`.
//! - Win32 process path resolution for live processes and fallbacks.

use proxlyn_windows::{
    resolve_process_path, MockRedirectContextSource, ProxlynRedirectContext,
    ProxlynRedirectContextRaw, RedirectContextError, RedirectContextSource, AF_INET, AF_INET6,
    SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT, SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS,
    SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS,
};
use std::mem::{align_of, offset_of, size_of};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::path::PathBuf;

#[test]
fn test_ioctl_constants_exact_values() {
    assert_eq!(
        SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS, 0x9800_00DC,
        "SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS must match Windows SDK _WSAIOW(IOC_VENDOR, 220)"
    );
    assert_eq!(
        SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT, 0x9800_00DD,
        "SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT must match Windows SDK _WSAIOW(IOC_VENDOR, 221)"
    );
    assert_eq!(
        SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS, 0x9800_00DE,
        "SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS must match Windows SDK _WSAIOW(IOC_VENDOR, 222)"
    );
}

#[test]
fn test_ioctl_mathematical_derivation() {
    const IOC_IN: u32 = 0x8000_0000;
    const IOC_VENDOR: u32 = 0x1800_0000;
    const fn wsaiow(code: u32) -> u32 {
        IOC_IN | IOC_VENDOR | code
    }

    assert_eq!(wsaiow(220), 0x9800_00DC);
    assert_eq!(wsaiow(221), 0x9800_00DD);
    assert_eq!(wsaiow(222), 0x9800_00DE);

    assert_eq!(wsaiow(220), SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS);
    assert_eq!(wsaiow(221), SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT);
    assert_eq!(wsaiow(222), SIO_SET_WFP_CONNECTION_REDIRECT_RECORDS);
}

#[test]
fn test_abi_layout_size_and_alignment() {
    assert_eq!(
        size_of::<ProxlynRedirectContextRaw>(),
        40,
        "PROXLYN_REDIRECT_CONTEXT size must be exactly 40 bytes"
    );
    assert_eq!(
        align_of::<ProxlynRedirectContextRaw>(),
        8,
        "PROXLYN_REDIRECT_CONTEXT alignment must be 8 bytes"
    );
}

#[test]
fn test_abi_layout_field_offsets() {
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, process_id),
        0,
        "process_id offset must be 0"
    );
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, destination_port),
        4,
        "destination_port offset must be 4"
    );
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, address_family),
        6,
        "address_family offset must be 6"
    );
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, destination_ip),
        8,
        "destination_ip offset must be 8"
    );
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, redirect_flags),
        24,
        "redirect_flags offset must be 24"
    );
    assert_eq!(
        offset_of!(ProxlynRedirectContextRaw, flow_id),
        32,
        "flow_id offset must be 32 (matching 8-byte UINT64 RedirectFlags at offset 24)"
    );
}

#[test]
fn test_raw_to_safe_conversion_ipv4() {
    let pid = 4321u32;
    let ipv4 = Ipv4Addr::new(93, 184, 216, 34);
    let port = 443u16;
    let flags = 0x0000_0100_0000_0001u64;
    let flow = 0x1122_3344_5566_7788u64;

    let raw = ProxlynRedirectContextRaw::new_v4(pid, ipv4, port, flags, flow);
    assert_eq!(raw.process_id, pid);
    assert_eq!(raw.destination_port, port);
    assert_eq!(raw.address_family, AF_INET);
    assert_eq!(raw.destination_ip[..4], [93, 184, 216, 34]);
    assert_eq!(raw.destination_ip[4..], [0u8; 12]);
    assert_eq!(raw.redirect_flags, flags);
    assert_eq!(raw.flow_id, flow);

    // Serialization roundtrip
    let bytes = raw.to_bytes();
    assert_eq!(bytes.len(), 40);
    let parsed = ProxlynRedirectContextRaw::from_bytes(&bytes).expect("Valid 40-byte slice");
    assert_eq!(raw, parsed);

    // Safe high-level wrapper conversion with path
    let test_path = PathBuf::from(r"C:\Program Files\Internet\curl.exe");
    let context = ProxlynRedirectContext::from_raw_with_path(&raw, Some(test_path.clone()))
        .expect("Valid IPv4 conversion");

    assert_eq!(context.process_id, pid);
    assert_eq!(
        context.destination,
        SocketAddr::V4(SocketAddrV4::new(ipv4, port))
    );
    assert_eq!(context.redirect_flags, flags);
    assert_eq!(context.flow_id, flow);
    assert_eq!(context.process_path, Some(test_path.clone()));

    // Conversion to DestinationIdentity
    let dest_id = context.destination_identity();
    assert_eq!(dest_id.ip(), Some(IpAddr::V4(ipv4)));
    assert_eq!(dest_id.port(), port);
    assert!(dest_id.is_intentional_ip());
    assert!(!dest_id.has_hostname());

    // Conversion to ApplicationIdentity
    let app_id = context.application_identity();
    assert_eq!(app_id.process_id(), Some(pid));
    assert_eq!(app_id.binary_name(), Some("curl.exe"));
    assert!(app_id.matches_binary_name("CURL.EXE"));
    assert!(app_id.matches_path(&test_path));
}

#[test]
fn test_raw_to_safe_conversion_ipv6() {
    let pid = 9876u32;
    let ipv6 = Ipv6Addr::new(
        0x2001, 0x0db8, 0x85a3, 0x0000, 0x0000, 0x8a2e, 0x0370, 0x7334,
    );
    let port = 8080u16;
    let flags = 0x0000_0200_0000_0002u64;
    let flow = 0xaabb_ccdd_eeff_0011u64;

    let raw = ProxlynRedirectContextRaw::new_v6(pid, ipv6, port, flags, flow);
    assert_eq!(raw.process_id, pid);
    assert_eq!(raw.destination_port, port);
    assert_eq!(raw.address_family, AF_INET6);
    assert_eq!(raw.destination_ip, ipv6.octets());
    assert_eq!(raw.redirect_flags, flags);
    assert_eq!(raw.flow_id, flow);

    // Serialization roundtrip
    let bytes = raw.to_bytes();
    assert_eq!(bytes.len(), 40);
    let parsed = ProxlynRedirectContextRaw::from_bytes(&bytes).expect("Valid 40-byte slice");
    assert_eq!(raw, parsed);

    // Safe high-level wrapper conversion without path
    let context =
        ProxlynRedirectContext::from_raw_with_path(&raw, None).expect("Valid IPv6 conversion");

    assert_eq!(context.process_id, pid);
    assert_eq!(
        context.destination,
        SocketAddr::V6(SocketAddrV6::new(ipv6, port, 0, 0))
    );
    assert_eq!(context.redirect_flags, flags);
    assert_eq!(context.flow_id, flow);
    assert_eq!(context.process_path, None);

    // Conversion to DestinationIdentity
    let dest_id = context.destination_identity();
    assert_eq!(dest_id.ip(), Some(IpAddr::V6(ipv6)));
    assert_eq!(dest_id.port(), port);
    assert!(dest_id.is_intentional_ip());

    // Conversion to ApplicationIdentity
    let app_id = context.application_identity();
    assert_eq!(app_id.process_id(), Some(pid));
    assert_eq!(app_id.binary_name(), None);
    assert_eq!(app_id.normalized_path(), None);
}

#[test]
fn test_unsupported_address_family() {
    let raw = ProxlynRedirectContextRaw {
        address_family: 999,
        ..Default::default()
    };
    let err = raw.destination_addr().unwrap_err();
    assert_eq!(err, RedirectContextError::UnsupportedAddressFamily(999));
}

#[test]
fn test_from_bytes_buffer_too_small() {
    let small_buffer = [0u8; 39];
    let err = ProxlynRedirectContextRaw::from_bytes(&small_buffer).unwrap_err();
    assert_eq!(
        err,
        RedirectContextError::BufferTooSmall {
            expected: 40,
            actual: 39
        }
    );
}

#[test]
fn test_mock_redirect_context_source() {
    let dest = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 53);
    let ctx = ProxlynRedirectContext::new(100, dest, 0, 42, None);
    let mock = MockRedirectContextSource::new()
        .with_context(ctx.clone())
        .with_records(vec![1, 2, 3, 4, 5]);

    // Query context
    let queried_ctx = mock.query_redirect_context().expect("Queried context");
    assert_eq!(queried_ctx, ctx);

    // Query records
    let queried_records = mock.query_redirect_records().expect("Queried records");
    assert_eq!(queried_records, vec![1, 2, 3, 4, 5]);

    // Set records
    mock.set_redirect_records(&[10, 20, 30])
        .expect("Set records");
    mock.set_redirect_records(&[40, 50]).expect("Set records 2");

    let applied = mock.get_applied_records();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[0], vec![10, 20, 30]);
    assert_eq!(applied[1], vec![40, 50]);

    // Test unconfigured mock errors
    let empty_mock = MockRedirectContextSource::new();
    assert!(empty_mock.query_redirect_context().is_err());
    assert!(empty_mock.query_redirect_records().is_err());
}

#[test]
fn test_process_path_resolution() {
    // Current running process must resolve to a valid executable path on Windows
    #[cfg(windows)]
    {
        let current_pid = std::process::id();
        let path = resolve_process_path(current_pid);
        assert!(path.is_some(), "Current process path must be resolvable");
        let p = path.unwrap();
        assert!(p.is_absolute());
        assert!(p.exists());
    }

    // PID 0 (System Idle) must return None gracefully
    assert_eq!(resolve_process_path(0), None);

    // Non-existent PID must return None gracefully without panicking
    assert_eq!(resolve_process_path(u32::MAX), None);
}

#[cfg(windows)]
#[test]
fn test_wfp_socket_ext_on_standard_socket() {
    use proxlyn_windows::{LiveRedirectSource, WfpSocketExt};
    use std::net::{TcpListener, TcpStream};

    // Create a local TCP loopback connection
    let listener = TcpListener::bind("127.0.0.1:0").expect("Bind loopback listener");
    let port = listener.local_addr().expect("Local addr").port();
    let stream = TcpStream::connect(format!("127.0.0.1:{port}")).expect("Connect loopback stream");

    // SIO_QUERY_WFP_CONNECTION_REDIRECT_CONTEXT on a non-redirected standard socket
    // must fail with WSAEINVAL (10022), correctly mapped to std::io::Error.
    let res = stream.query_redirect_context();
    assert!(
        res.is_err(),
        "Querying redirect context on non-redirected socket must fail"
    );
    let err = res.unwrap_err();
    assert_eq!(
        err.raw_os_error(),
        Some(10022), // WSAEINVAL
        "Expected WSAEINVAL for standard socket"
    );

    // SIO_QUERY_WFP_CONNECTION_REDIRECT_RECORDS similarly returns WSAEINVAL
    let res_rec = stream.query_redirect_records();
    assert!(res_rec.is_err());
    assert_eq!(res_rec.unwrap_err().raw_os_error(), Some(10022));

    // Also verify LiveRedirectSource wrapper implementing RedirectContextSource
    let live_source = LiveRedirectSource(stream);
    let live_res = live_source.query_redirect_context();
    assert!(live_res.is_err());
    assert_eq!(live_res.unwrap_err().raw_os_error(), Some(10022));
}
