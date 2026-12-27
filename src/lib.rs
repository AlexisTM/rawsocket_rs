use pnet::datalink::{self, NetworkInterface};
use pnet::packet::Packet;
use pnet::packet::ethernet::{EtherType, EthernetPacket as EthernetPacketRs};
use pnet::util::MacAddr;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use pyo3_async_runtimes::tokio::future_into_py;
use std::sync::Arc;

pub mod server;
pub mod socket;
use socket::RawSocket as RawSocketRs;

#[pyclass]
struct RawSocket {
    socket: Arc<RawSocketRs>,
}

#[pyclass]
pub struct EthernetPacket {
    // pnet packets borrow their buffer, which Python classes cannot do.
    packet_data: Vec<u8>,
    destination: MacAddr,
    source: MacAddr,
    ethertype: EtherType,
}

#[pymethods]
impl EthernetPacket {
    #[new]
    fn new(packet_data: Vec<u8>) -> PyResult<Self> {
        let packet = EthernetPacketRs::new(&packet_data)
            .ok_or_else(|| PyValueError::new_err("Invalid Ethernet packet data"))?;
        let destination = packet.get_destination();
        let source = packet.get_source();
        let ethertype = packet.get_ethertype();
        Ok(Self {
            packet_data,
            destination,
            source,
            ethertype,
        })
    }

    #[getter]
    fn payload<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        let packet = EthernetPacketRs::new(&self.packet_data).expect("validated in new");
        PyBytes::new(py, packet.payload())
    }

    #[getter]
    fn destination<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.destination.octets())
    }

    #[getter]
    fn source<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.source.octets())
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
        Ok(Self {
            socket: Arc::new(RawSocketRs::new(interface_name)?),
        })
    }

    fn send<'py>(
        &self,
        py: Python<'py>,
        dest: &[u8],
        ethertype: u16,
        payload: &[u8],
    ) -> PyResult<Bound<'py, PyAny>> {
        let dest = <[u8; 6]>::try_from(dest)
            .map_err(|_| PyValueError::new_err("Destination MAC address must be 6 bytes"))?;
        let payload = payload.to_owned();
        let socket = self.socket.clone();

        future_into_py(py, async move {
            socket
                .send(dest.into(), EtherType(ethertype), &payload)
                .await?;
            Ok(())
        })
    }

    fn recv<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let socket = self.socket.clone();
        future_into_py(py, async move { EthernetPacket::new(socket.recv().await?) })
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

// Convert from the pnet NetworkInterface to our Python-exposed wrapper.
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
fn rawsocket(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RawSocket>()?;
    m.add_class::<EthernetPacket>()?;
    m.add_class::<InterfaceWrapper>()?;
    m.add_function(wrap_pyfunction!(list_interfaces, m)?)?;
    Ok(())
}
