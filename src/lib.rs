// Allow the lints that warns about unsafe operations and non-local impls.
// This is necessary for PyO3's macros in Rust 2024 edition and is safe here.
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(non_local_definitions)]

use pnet::datalink::{self, NetworkInterface};
use pnet::packet::Packet;
use pnet::packet::ethernet::{EtherType, EthernetPacket as EthernetPacketRs};
use pnet::util::MacAddr;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use pyo3_asyncio::tokio::future_into_py;
use std::sync::Arc;
use tokio::runtime::Runtime;
use tokio::sync::Mutex;

mod socket;
use socket::RawSocket as RawSocketRs;

#[pyclass]
#[derive(Clone)]
struct RawSocket {
    socket: Arc<Mutex<RawSocketRs>>,
    _rt: Arc<Runtime>,
}

#[pyclass]
pub struct EthernetPacket {
    // The pnet library uses zerocopy which conflicts on lifetimes when passing it to Python
    packet_data: Vec<u8>,
    pub destination: MacAddr,
    pub source: MacAddr,
    pub ethertype: EtherType,
}

#[pymethods]
impl EthernetPacket {
    #[new]
    fn new(packet_data: Vec<u8>) -> PyResult<Self> {
        // Create a temporary view to parse the packet.
        let packet_view = EthernetPacketRs::new(&packet_data)
            .ok_or_else(|| PyValueError::new_err("Invalid Ethernet packet data"))?;

        let destination = packet_view.get_destination();
        let source = packet_view.get_source();
        let ethertype = packet_view.get_ethertype();
        Ok(Self {
            packet_data,
            destination,
            source,
            ethertype,
        })
    }

    #[getter]
    fn payload<'p>(&self, py: Python<'p>) -> PyResult<Py<PyBytes>> {
        let packet = EthernetPacketRs::new(&self.packet_data).unwrap();
        Ok(PyBytes::new(py, packet.payload()).into())
    }
    #[getter]
    fn destination<'p>(&self, py: Python<'p>) -> Py<PyBytes> {
        PyBytes::new(py, &self.destination.octets()).into()
    }

    #[getter]
    fn source<'p>(&self, py: Python<'p>) -> Py<PyBytes> {
        PyBytes::new(py, &self.source.octets()).into()
    }

    #[getter]
    fn ethertype(&self) -> u16 {
        self.ethertype.0
    }
}

#[pymethods]
impl RawSocket {
    #[new]
    fn new(interface_name: &str) -> PyResult<Self> {
        let rt = Arc::new(Runtime::new()?);
        let socket = rt.block_on(async {
            RawSocketRs::new(interface_name)
                .await
                .map_err(|e| pyo3::exceptions::PyIOError::new_err(e.to_string()))
        })?;
        Ok(RawSocket {
            socket: Arc::new(Mutex::new(socket)),
            _rt: rt,
        })
    }

    fn send<'p>(
        &self,
        py: Python<'p>,
        dest: &[u8],
        ethertype: u16,
        payload: &[u8],
    ) -> PyResult<&'p PyAny> {
        let dest_mac = MacAddr::from(<[u8; 6]>::try_from(dest).map_err(|_| {
            pyo3::exceptions::PyValueError::new_err("Destination MAC address must be 6 bytes")
        })?);
        let eth_type = EtherType::new(ethertype);
        let payload_owned = payload.to_owned();
        let socket = self.socket.clone();

        future_into_py(py, async move {
            let mut s = socket.lock().await;
            s.send(dest_mac, eth_type, &payload_owned)
                .await
                .map_err(|e| pyo3::exceptions::PyIOError::new_err(e.to_string()))?;
            Ok(())
        })
    }

    fn recv<'p>(&self, py: Python<'p>) -> PyResult<&'p PyAny> {
        let socket = self.socket.clone();
        future_into_py(py, async move {
            let mut s = socket.lock().await;
            let packet_data = s
                .recv()
                .await
                .map_err(|e| pyo3::exceptions::PyIOError::new_err(e.to_string()))?;

            EthernetPacket::new(packet_data)
        })
    }
}
/// A Python class representing a network interface.
#[pyclass(name = "Interface")]
struct InterfaceWrapper {
    #[pyo3(get)]
    name: String,
    #[pyo3(get)]
    description: String,
    #[pyo3(get)]
    mac: Option<String>,
    #[pyo3(get)]
    ips: Vec<String>,
    #[pyo3(get)]
    is_up: bool,
    #[pyo3(get)]
    is_broadcast: bool,
    #[pyo3(get)]
    is_loopback: bool,
    #[pyo3(get)]
    is_point_to_point: bool,
    #[pyo3(get)]
    is_multicast: bool,
}

#[pymethods]
impl InterfaceWrapper {
    /// Returns a string representation of the interface.
    fn __repr__(&self) -> String {
        format!(
            "<Interface name='{}' mac='{}' ips={:?}>",
            self.name,
            self.mac.as_deref().unwrap_or("N/A"),
            self.ips
        )
    }
}

// Convert from the pnet NetworkInterface to our Python--exposed wrapper.
impl From<NetworkInterface> for InterfaceWrapper {
    fn from(iface: NetworkInterface) -> Self {
        let is_up = iface.is_up();
        let is_broadcast = iface.is_broadcast();
        let is_loopback = iface.is_loopback();
        let is_point_to_point = iface.is_point_to_point();
        let is_multicast = iface.is_multicast();
        InterfaceWrapper {
            name: iface.name,
            description: iface.description,
            mac: iface.mac.map(|mac| mac.to_string()),
            ips: iface.ips.into_iter().map(|ip| ip.to_string()).collect(),
            is_up,
            is_broadcast,
            is_loopback,
            is_point_to_point,
            is_multicast,
        }
    }
}

/// Returns a list of available network interfaces with all their details.
#[pyfunction]
fn list_interfaces() -> PyResult<Vec<InterfaceWrapper>> {
    Ok(datalink::interfaces().into_iter().map(Into::into).collect())
}

#[pymodule]
fn rawsocket(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<RawSocket>()?;
    m.add_class::<EthernetPacket>()?;
    m.add_class::<InterfaceWrapper>()?;
    m.add_function(wrap_pyfunction!(list_interfaces, m)?)?;
    Ok(())
}
