//! Taxonomía del catálogo: 16 categorías y 123 subcategorías.
//!
//! Generado el 2026-12-09 por `generar_rust.py` a partir del prototipo validado contra el feed
//! de CVA (8,526 artículos). Desde que se commiteó, ESTE archivo es la fuente de verdad:
//! los cambios se hacen aquí y se prueban con las pruebas de este módulo.

use crate::domain::component::{ComponentKind, Specs, StorageKind};
use serde::{Deserialize, Serialize};

/// Categoría: el grupo general con el que se navega el catálogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    #[serde(rename = "components")]
    Components,
    #[serde(rename = "peripherals")]
    Peripherals,
    #[serde(rename = "displays")]
    Displays,
    #[serde(rename = "storage")]
    Storage,
    #[serde(rename = "power")]
    Power,
    #[serde(rename = "networking")]
    Networking,
    #[serde(rename = "printing")]
    Printing,
    #[serde(rename = "software_services")]
    SoftwareServices,
    #[serde(rename = "servers")]
    Servers,
    #[serde(rename = "security")]
    Security,
    #[serde(rename = "accessories")]
    Accessories,
    #[serde(rename = "pos")]
    Pos,
    #[serde(rename = "devices")]
    Devices,
    #[serde(rename = "gaming")]
    Gaming,
    #[serde(rename = "home")]
    Home,
    #[serde(rename = "other")]
    Other,
}

impl Category {
    /// Todas, en el orden en que se muestran.
    pub const ALL: &'static [Category] = &[
        Category::Components,
        Category::Peripherals,
        Category::Displays,
        Category::Storage,
        Category::Power,
        Category::Networking,
        Category::Printing,
        Category::SoftwareServices,
        Category::Servers,
        Category::Security,
        Category::Accessories,
        Category::Pos,
        Category::Devices,
        Category::Gaming,
        Category::Home,
        Category::Other,
    ];

    /// Código estable: se guarda en la base y viaja a la interfaz.
    pub const fn code(self) -> &'static str {
        match self {
            Category::Components => "components",
            Category::Peripherals => "peripherals",
            Category::Displays => "displays",
            Category::Storage => "storage",
            Category::Power => "power",
            Category::Networking => "networking",
            Category::Printing => "printing",
            Category::SoftwareServices => "software_services",
            Category::Servers => "servers",
            Category::Security => "security",
            Category::Accessories => "accessories",
            Category::Pos => "pos",
            Category::Devices => "devices",
            Category::Gaming => "gaming",
            Category::Home => "home",
            Category::Other => "other",
        }
    }

    /// Nombre para la interfaz.
    pub const fn label(self) -> &'static str {
        match self {
            Category::Components => "Componentes de cómputo",
            Category::Peripherals => "Periféricos",
            Category::Displays => "Pantallas y proyección",
            Category::Storage => "Almacenamiento",
            Category::Power => "Energía",
            Category::Networking => "Redes y telefonía",
            Category::Printing => "Impresión y digitalización",
            Category::SoftwareServices => "Software y servicios",
            Category::Servers => "Servidores",
            Category::Security => "Seguridad y videovigilancia",
            Category::Accessories => "Accesorios de cómputo",
            Category::Pos => "Punto de venta",
            Category::Devices => "Equipo armado",
            Category::Gaming => "Gaming y mobiliario",
            Category::Home => "Hogar y consumo",
            Category::Other => "Otros",
        }
    }

    /// Subcategorías de la categoría, en el orden en que se muestran.
    pub const fn subcategories(self) -> &'static [Subcategory] {
        match self {
            Category::Components => &[
                Subcategory::Cases,
                Subcategory::Motherboards,
                Subcategory::Ram,
                Subcategory::Cpus,
                Subcategory::LiquidCoolers,
                Subcategory::Gpus,
                Subcategory::CaseFans,
                Subcategory::AirCoolers,
                Subcategory::OpticalDrives,
                Subcategory::ExpansionCards,
            ],
            Category::Peripherals => &[
                Subcategory::Headsets,
                Subcategory::Mice,
                Subcategory::Webcams,
                Subcategory::KeyboardMouseKits,
                Subcategory::Keyboards,
                Subcategory::Speakers,
                Subcategory::NumericKeypads,
                Subcategory::Presenters,
            ],
            Category::Displays => &[
                Subcategory::Monitors,
                Subcategory::SignageMonitors,
                Subcategory::Projectors,
                Subcategory::Tvs,
                Subcategory::TouchMonitors,
                Subcategory::ProjectorAccessories,
                Subcategory::InteractiveDisplays,
                Subcategory::PosMonitors,
                Subcategory::InteractiveModules,
                Subcategory::Videowalls,
                Subcategory::GamingMonitors,
            ],
            Category::Storage => &[
                Subcategory::InternalSsd,
                Subcategory::InternalHdd,
                Subcategory::ExternalDrives,
                Subcategory::Nas,
                Subcategory::UsbDrives,
                Subcategory::MemoryCards,
                Subcategory::BackupUnits,
                Subcategory::NasMemory,
            ],
            Category::Power => &[
                Subcategory::Ups,
                Subcategory::Regulators,
                Subcategory::UpsBatteries,
                Subcategory::Psus,
                Subcategory::PowerCables,
                Subcategory::SpecificPsus,
                Subcategory::Pdus,
                Subcategory::PowerAccessories,
                Subcategory::Solar,
            ],
            Category::Networking => &[
                Subcategory::Switches,
                Subcategory::NetworkAccessories,
                Subcategory::NetworkCables,
                Subcategory::Routers,
                Subcategory::NetworkCards,
                Subcategory::AccessPoints,
                Subcategory::Phones,
                Subcategory::Repeaters,
                Subcategory::GponFiber,
                Subcategory::ApControllers,
                Subcategory::Pbx,
            ],
            Category::Printing => &[
                Subcategory::PrinterSupplies,
                Subcategory::Printers,
                Subcategory::Multifunction,
                Subcategory::Scanners,
                Subcategory::Printer3dSupplies,
                Subcategory::PrinterAccessories,
                Subcategory::Plotters,
            ],
            Category::SoftwareServices => &[
                Subcategory::Warranties,
                Subcategory::SoftwareLicenses,
                Subcategory::InfrastructureLicenses,
                Subcategory::SupportServices,
                Subcategory::OperatingSystems,
                Subcategory::OfficeLicenses,
                Subcategory::SecurityLicenses,
            ],
            Category::Servers => &[
                Subcategory::ServerDrives,
                Subcategory::ServerAccessories,
                Subcategory::Servers,
                Subcategory::Racks,
                Subcategory::ServerMemory,
                Subcategory::ServerCpus,
                Subcategory::ServerCooling,
                Subcategory::ControllerCards,
                Subcategory::DatacenterCooling,
            ],
            Category::Security => &[
                Subcategory::SurveillanceCameras,
                Subcategory::Recorders,
                Subcategory::CameraAccessories,
                Subcategory::AccessControl,
                Subcategory::Alarms,
            ],
            Category::Accessories => &[
                Subcategory::Cables,
                Subcategory::UsbAdapters,
                Subcategory::Mounts,
                Subcategory::ComputerAccessory,
                Subcategory::Bags,
                Subcategory::Cleaning,
                Subcategory::Chargers,
                Subcategory::LaptopAccessory,
                Subcategory::MousePads,
                Subcategory::DriveEnclosures,
            ],
            Category::Pos => &[
                Subcategory::BarcodeScanners,
                Subcategory::PosTerminals,
                Subcategory::CashDrawers,
                Subcategory::Kiosks,
                Subcategory::Scales,
            ],
            Category::Devices => &[
                Subcategory::Laptops,
                Subcategory::DesktopPcs,
                Subcategory::Tablets,
                Subcategory::Workstations,
                Subcategory::MiniPcs,
                Subcategory::AllInOnes,
                Subcategory::GamingLaptops,
                Subcategory::GamingPcs,
            ],
            Category::Gaming => &[
                Subcategory::Furniture,
                Subcategory::Controllers,
                Subcategory::Desks,
                Subcategory::Consoles,
            ],
            Category::Home => &[
                Subcategory::SmartHome,
                Subcategory::Smartwatches,
                Subcategory::Appliances,
                Subcategory::Pets,
                Subcategory::Robots,
                Subcategory::DigitalCameras,
                Subcategory::DeskFans,
            ],
            Category::Other => &[
                Subcategory::Tools,
                Subcategory::SpareParts,
                Subcategory::Misc,
                Subcategory::Unclassified,
            ],
        }
    }
}

/// Subcategoría: el subgrupo con el que se navega y la unidad que clasifica.
/// El código serializado es el que viaja a la interfaz.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Subcategory {
    #[serde(rename = "cables")]
    Cables,
    #[serde(rename = "usb_adapters")]
    UsbAdapters,
    #[serde(rename = "mounts")]
    Mounts,
    #[serde(rename = "computer_accessory")]
    ComputerAccessory,
    #[serde(rename = "bags")]
    Bags,
    #[serde(rename = "cleaning")]
    Cleaning,
    #[serde(rename = "chargers")]
    Chargers,
    #[serde(rename = "laptop_accessory")]
    LaptopAccessory,
    #[serde(rename = "mouse_pads")]
    MousePads,
    #[serde(rename = "drive_enclosures")]
    DriveEnclosures,
    #[serde(rename = "internal_ssd")]
    InternalSsd,
    #[serde(rename = "internal_hdd")]
    InternalHdd,
    #[serde(rename = "external_drives")]
    ExternalDrives,
    #[serde(rename = "nas")]
    Nas,
    #[serde(rename = "usb_drives")]
    UsbDrives,
    #[serde(rename = "memory_cards")]
    MemoryCards,
    #[serde(rename = "backup_units")]
    BackupUnits,
    #[serde(rename = "nas_memory")]
    NasMemory,
    #[serde(rename = "cases")]
    Cases,
    #[serde(rename = "motherboards")]
    Motherboards,
    #[serde(rename = "ram")]
    Ram,
    #[serde(rename = "cpus")]
    Cpus,
    #[serde(rename = "liquid_coolers")]
    LiquidCoolers,
    #[serde(rename = "gpus")]
    Gpus,
    #[serde(rename = "case_fans")]
    CaseFans,
    #[serde(rename = "air_coolers")]
    AirCoolers,
    #[serde(rename = "optical_drives")]
    OpticalDrives,
    #[serde(rename = "expansion_cards")]
    ExpansionCards,
    #[serde(rename = "ups")]
    Ups,
    #[serde(rename = "regulators")]
    Regulators,
    #[serde(rename = "ups_batteries")]
    UpsBatteries,
    #[serde(rename = "psus")]
    Psus,
    #[serde(rename = "power_cables")]
    PowerCables,
    #[serde(rename = "specific_psus")]
    SpecificPsus,
    #[serde(rename = "pdus")]
    Pdus,
    #[serde(rename = "power_accessories")]
    PowerAccessories,
    #[serde(rename = "solar")]
    Solar,
    #[serde(rename = "laptops")]
    Laptops,
    #[serde(rename = "desktop_pcs")]
    DesktopPcs,
    #[serde(rename = "tablets")]
    Tablets,
    #[serde(rename = "workstations")]
    Workstations,
    #[serde(rename = "mini_pcs")]
    MiniPcs,
    #[serde(rename = "all_in_ones")]
    AllInOnes,
    #[serde(rename = "gaming_laptops")]
    GamingLaptops,
    #[serde(rename = "gaming_pcs")]
    GamingPcs,
    #[serde(rename = "furniture")]
    Furniture,
    #[serde(rename = "controllers")]
    Controllers,
    #[serde(rename = "desks")]
    Desks,
    #[serde(rename = "consoles")]
    Consoles,
    #[serde(rename = "smart_home")]
    SmartHome,
    #[serde(rename = "smartwatches")]
    Smartwatches,
    #[serde(rename = "appliances")]
    Appliances,
    #[serde(rename = "pets")]
    Pets,
    #[serde(rename = "robots")]
    Robots,
    #[serde(rename = "digital_cameras")]
    DigitalCameras,
    #[serde(rename = "desk_fans")]
    DeskFans,
    #[serde(rename = "printer_supplies")]
    PrinterSupplies,
    #[serde(rename = "printers")]
    Printers,
    #[serde(rename = "multifunction")]
    Multifunction,
    #[serde(rename = "scanners")]
    Scanners,
    #[serde(rename = "printer_3d_supplies")]
    Printer3dSupplies,
    #[serde(rename = "printer_accessories")]
    PrinterAccessories,
    #[serde(rename = "plotters")]
    Plotters,
    #[serde(rename = "tools")]
    Tools,
    #[serde(rename = "spare_parts")]
    SpareParts,
    #[serde(rename = "misc")]
    Misc,
    #[serde(rename = "unclassified")]
    #[default]
    Unclassified,
    #[serde(rename = "monitors")]
    Monitors,
    #[serde(rename = "signage_monitors")]
    SignageMonitors,
    #[serde(rename = "projectors")]
    Projectors,
    #[serde(rename = "tvs")]
    Tvs,
    #[serde(rename = "touch_monitors")]
    TouchMonitors,
    #[serde(rename = "projector_accessories")]
    ProjectorAccessories,
    #[serde(rename = "interactive_displays")]
    InteractiveDisplays,
    #[serde(rename = "pos_monitors")]
    PosMonitors,
    #[serde(rename = "interactive_modules")]
    InteractiveModules,
    #[serde(rename = "videowalls")]
    Videowalls,
    #[serde(rename = "gaming_monitors")]
    GamingMonitors,
    #[serde(rename = "headsets")]
    Headsets,
    #[serde(rename = "mice")]
    Mice,
    #[serde(rename = "webcams")]
    Webcams,
    #[serde(rename = "keyboard_mouse_kits")]
    KeyboardMouseKits,
    #[serde(rename = "keyboards")]
    Keyboards,
    #[serde(rename = "speakers")]
    Speakers,
    #[serde(rename = "numeric_keypads")]
    NumericKeypads,
    #[serde(rename = "presenters")]
    Presenters,
    #[serde(rename = "barcode_scanners")]
    BarcodeScanners,
    #[serde(rename = "pos_terminals")]
    PosTerminals,
    #[serde(rename = "cash_drawers")]
    CashDrawers,
    #[serde(rename = "kiosks")]
    Kiosks,
    #[serde(rename = "scales")]
    Scales,
    #[serde(rename = "switches")]
    Switches,
    #[serde(rename = "network_accessories")]
    NetworkAccessories,
    #[serde(rename = "network_cables")]
    NetworkCables,
    #[serde(rename = "routers")]
    Routers,
    #[serde(rename = "network_cards")]
    NetworkCards,
    #[serde(rename = "access_points")]
    AccessPoints,
    #[serde(rename = "phones")]
    Phones,
    #[serde(rename = "repeaters")]
    Repeaters,
    #[serde(rename = "gpon_fiber")]
    GponFiber,
    #[serde(rename = "ap_controllers")]
    ApControllers,
    #[serde(rename = "pbx")]
    Pbx,
    #[serde(rename = "surveillance_cameras")]
    SurveillanceCameras,
    #[serde(rename = "recorders")]
    Recorders,
    #[serde(rename = "camera_accessories")]
    CameraAccessories,
    #[serde(rename = "access_control")]
    AccessControl,
    #[serde(rename = "alarms")]
    Alarms,
    #[serde(rename = "server_drives")]
    ServerDrives,
    #[serde(rename = "server_accessories")]
    ServerAccessories,
    #[serde(rename = "servers")]
    Servers,
    #[serde(rename = "racks")]
    Racks,
    #[serde(rename = "server_memory")]
    ServerMemory,
    #[serde(rename = "server_cpus")]
    ServerCpus,
    #[serde(rename = "server_cooling")]
    ServerCooling,
    #[serde(rename = "controller_cards")]
    ControllerCards,
    #[serde(rename = "datacenter_cooling")]
    DatacenterCooling,
    #[serde(rename = "warranties")]
    Warranties,
    #[serde(rename = "software_licenses")]
    SoftwareLicenses,
    #[serde(rename = "infrastructure_licenses")]
    InfrastructureLicenses,
    #[serde(rename = "support_services")]
    SupportServices,
    #[serde(rename = "operating_systems")]
    OperatingSystems,
    #[serde(rename = "office_licenses")]
    OfficeLicenses,
    #[serde(rename = "security_licenses")]
    SecurityLicenses,
}

impl Subcategory {
    /// Todas, en el orden de la taxonomía (agrupa por categoría).
    pub const ALL: &'static [Subcategory] = &[
        Subcategory::Cables,
        Subcategory::UsbAdapters,
        Subcategory::Mounts,
        Subcategory::ComputerAccessory,
        Subcategory::Bags,
        Subcategory::Cleaning,
        Subcategory::Chargers,
        Subcategory::LaptopAccessory,
        Subcategory::MousePads,
        Subcategory::DriveEnclosures,
        Subcategory::InternalSsd,
        Subcategory::InternalHdd,
        Subcategory::ExternalDrives,
        Subcategory::Nas,
        Subcategory::UsbDrives,
        Subcategory::MemoryCards,
        Subcategory::BackupUnits,
        Subcategory::NasMemory,
        Subcategory::Cases,
        Subcategory::Motherboards,
        Subcategory::Ram,
        Subcategory::Cpus,
        Subcategory::LiquidCoolers,
        Subcategory::Gpus,
        Subcategory::CaseFans,
        Subcategory::AirCoolers,
        Subcategory::OpticalDrives,
        Subcategory::ExpansionCards,
        Subcategory::Ups,
        Subcategory::Regulators,
        Subcategory::UpsBatteries,
        Subcategory::Psus,
        Subcategory::PowerCables,
        Subcategory::SpecificPsus,
        Subcategory::Pdus,
        Subcategory::PowerAccessories,
        Subcategory::Solar,
        Subcategory::Laptops,
        Subcategory::DesktopPcs,
        Subcategory::Tablets,
        Subcategory::Workstations,
        Subcategory::MiniPcs,
        Subcategory::AllInOnes,
        Subcategory::GamingLaptops,
        Subcategory::GamingPcs,
        Subcategory::Furniture,
        Subcategory::Controllers,
        Subcategory::Desks,
        Subcategory::Consoles,
        Subcategory::SmartHome,
        Subcategory::Smartwatches,
        Subcategory::Appliances,
        Subcategory::Pets,
        Subcategory::Robots,
        Subcategory::DigitalCameras,
        Subcategory::DeskFans,
        Subcategory::PrinterSupplies,
        Subcategory::Printers,
        Subcategory::Multifunction,
        Subcategory::Scanners,
        Subcategory::Printer3dSupplies,
        Subcategory::PrinterAccessories,
        Subcategory::Plotters,
        Subcategory::Tools,
        Subcategory::SpareParts,
        Subcategory::Misc,
        Subcategory::Unclassified,
        Subcategory::Monitors,
        Subcategory::SignageMonitors,
        Subcategory::Projectors,
        Subcategory::Tvs,
        Subcategory::TouchMonitors,
        Subcategory::ProjectorAccessories,
        Subcategory::InteractiveDisplays,
        Subcategory::PosMonitors,
        Subcategory::InteractiveModules,
        Subcategory::Videowalls,
        Subcategory::GamingMonitors,
        Subcategory::Headsets,
        Subcategory::Mice,
        Subcategory::Webcams,
        Subcategory::KeyboardMouseKits,
        Subcategory::Keyboards,
        Subcategory::Speakers,
        Subcategory::NumericKeypads,
        Subcategory::Presenters,
        Subcategory::BarcodeScanners,
        Subcategory::PosTerminals,
        Subcategory::CashDrawers,
        Subcategory::Kiosks,
        Subcategory::Scales,
        Subcategory::Switches,
        Subcategory::NetworkAccessories,
        Subcategory::NetworkCables,
        Subcategory::Routers,
        Subcategory::NetworkCards,
        Subcategory::AccessPoints,
        Subcategory::Phones,
        Subcategory::Repeaters,
        Subcategory::GponFiber,
        Subcategory::ApControllers,
        Subcategory::Pbx,
        Subcategory::SurveillanceCameras,
        Subcategory::Recorders,
        Subcategory::CameraAccessories,
        Subcategory::AccessControl,
        Subcategory::Alarms,
        Subcategory::ServerDrives,
        Subcategory::ServerAccessories,
        Subcategory::Servers,
        Subcategory::Racks,
        Subcategory::ServerMemory,
        Subcategory::ServerCpus,
        Subcategory::ServerCooling,
        Subcategory::ControllerCards,
        Subcategory::DatacenterCooling,
        Subcategory::Warranties,
        Subcategory::SoftwareLicenses,
        Subcategory::InfrastructureLicenses,
        Subcategory::SupportServices,
        Subcategory::OperatingSystems,
        Subcategory::OfficeLicenses,
        Subcategory::SecurityLicenses,
    ];

    /// Código estable (p. ej. `internal_ssd`).
    pub const fn code(self) -> &'static str {
        match self {
            Subcategory::Cables => "cables",
            Subcategory::UsbAdapters => "usb_adapters",
            Subcategory::Mounts => "mounts",
            Subcategory::ComputerAccessory => "computer_accessory",
            Subcategory::Bags => "bags",
            Subcategory::Cleaning => "cleaning",
            Subcategory::Chargers => "chargers",
            Subcategory::LaptopAccessory => "laptop_accessory",
            Subcategory::MousePads => "mouse_pads",
            Subcategory::DriveEnclosures => "drive_enclosures",
            Subcategory::InternalSsd => "internal_ssd",
            Subcategory::InternalHdd => "internal_hdd",
            Subcategory::ExternalDrives => "external_drives",
            Subcategory::Nas => "nas",
            Subcategory::UsbDrives => "usb_drives",
            Subcategory::MemoryCards => "memory_cards",
            Subcategory::BackupUnits => "backup_units",
            Subcategory::NasMemory => "nas_memory",
            Subcategory::Cases => "cases",
            Subcategory::Motherboards => "motherboards",
            Subcategory::Ram => "ram",
            Subcategory::Cpus => "cpus",
            Subcategory::LiquidCoolers => "liquid_coolers",
            Subcategory::Gpus => "gpus",
            Subcategory::CaseFans => "case_fans",
            Subcategory::AirCoolers => "air_coolers",
            Subcategory::OpticalDrives => "optical_drives",
            Subcategory::ExpansionCards => "expansion_cards",
            Subcategory::Ups => "ups",
            Subcategory::Regulators => "regulators",
            Subcategory::UpsBatteries => "ups_batteries",
            Subcategory::Psus => "psus",
            Subcategory::PowerCables => "power_cables",
            Subcategory::SpecificPsus => "specific_psus",
            Subcategory::Pdus => "pdus",
            Subcategory::PowerAccessories => "power_accessories",
            Subcategory::Solar => "solar",
            Subcategory::Laptops => "laptops",
            Subcategory::DesktopPcs => "desktop_pcs",
            Subcategory::Tablets => "tablets",
            Subcategory::Workstations => "workstations",
            Subcategory::MiniPcs => "mini_pcs",
            Subcategory::AllInOnes => "all_in_ones",
            Subcategory::GamingLaptops => "gaming_laptops",
            Subcategory::GamingPcs => "gaming_pcs",
            Subcategory::Furniture => "furniture",
            Subcategory::Controllers => "controllers",
            Subcategory::Desks => "desks",
            Subcategory::Consoles => "consoles",
            Subcategory::SmartHome => "smart_home",
            Subcategory::Smartwatches => "smartwatches",
            Subcategory::Appliances => "appliances",
            Subcategory::Pets => "pets",
            Subcategory::Robots => "robots",
            Subcategory::DigitalCameras => "digital_cameras",
            Subcategory::DeskFans => "desk_fans",
            Subcategory::PrinterSupplies => "printer_supplies",
            Subcategory::Printers => "printers",
            Subcategory::Multifunction => "multifunction",
            Subcategory::Scanners => "scanners",
            Subcategory::Printer3dSupplies => "printer_3d_supplies",
            Subcategory::PrinterAccessories => "printer_accessories",
            Subcategory::Plotters => "plotters",
            Subcategory::Tools => "tools",
            Subcategory::SpareParts => "spare_parts",
            Subcategory::Misc => "misc",
            Subcategory::Unclassified => "unclassified",
            Subcategory::Monitors => "monitors",
            Subcategory::SignageMonitors => "signage_monitors",
            Subcategory::Projectors => "projectors",
            Subcategory::Tvs => "tvs",
            Subcategory::TouchMonitors => "touch_monitors",
            Subcategory::ProjectorAccessories => "projector_accessories",
            Subcategory::InteractiveDisplays => "interactive_displays",
            Subcategory::PosMonitors => "pos_monitors",
            Subcategory::InteractiveModules => "interactive_modules",
            Subcategory::Videowalls => "videowalls",
            Subcategory::GamingMonitors => "gaming_monitors",
            Subcategory::Headsets => "headsets",
            Subcategory::Mice => "mice",
            Subcategory::Webcams => "webcams",
            Subcategory::KeyboardMouseKits => "keyboard_mouse_kits",
            Subcategory::Keyboards => "keyboards",
            Subcategory::Speakers => "speakers",
            Subcategory::NumericKeypads => "numeric_keypads",
            Subcategory::Presenters => "presenters",
            Subcategory::BarcodeScanners => "barcode_scanners",
            Subcategory::PosTerminals => "pos_terminals",
            Subcategory::CashDrawers => "cash_drawers",
            Subcategory::Kiosks => "kiosks",
            Subcategory::Scales => "scales",
            Subcategory::Switches => "switches",
            Subcategory::NetworkAccessories => "network_accessories",
            Subcategory::NetworkCables => "network_cables",
            Subcategory::Routers => "routers",
            Subcategory::NetworkCards => "network_cards",
            Subcategory::AccessPoints => "access_points",
            Subcategory::Phones => "phones",
            Subcategory::Repeaters => "repeaters",
            Subcategory::GponFiber => "gpon_fiber",
            Subcategory::ApControllers => "ap_controllers",
            Subcategory::Pbx => "pbx",
            Subcategory::SurveillanceCameras => "surveillance_cameras",
            Subcategory::Recorders => "recorders",
            Subcategory::CameraAccessories => "camera_accessories",
            Subcategory::AccessControl => "access_control",
            Subcategory::Alarms => "alarms",
            Subcategory::ServerDrives => "server_drives",
            Subcategory::ServerAccessories => "server_accessories",
            Subcategory::Servers => "servers",
            Subcategory::Racks => "racks",
            Subcategory::ServerMemory => "server_memory",
            Subcategory::ServerCpus => "server_cpus",
            Subcategory::ServerCooling => "server_cooling",
            Subcategory::ControllerCards => "controller_cards",
            Subcategory::DatacenterCooling => "datacenter_cooling",
            Subcategory::Warranties => "warranties",
            Subcategory::SoftwareLicenses => "software_licenses",
            Subcategory::InfrastructureLicenses => "infrastructure_licenses",
            Subcategory::SupportServices => "support_services",
            Subcategory::OperatingSystems => "operating_systems",
            Subcategory::OfficeLicenses => "office_licenses",
            Subcategory::SecurityLicenses => "security_licenses",
        }
    }

    /// Nombre para la interfaz.
    pub const fn label(self) -> &'static str {
        match self {
            Subcategory::Cables => "Cables",
            Subcategory::UsbAdapters => "Adaptadores y hubs USB",
            Subcategory::Mounts => "Soportes",
            Subcategory::ComputerAccessory => "Accesorio de cómputo",
            Subcategory::Bags => "Mochilas y fundas",
            Subcategory::Cleaning => "Limpieza y mantenimiento",
            Subcategory::Chargers => "Cargadores",
            Subcategory::LaptopAccessory => "Accesorios de laptop",
            Subcategory::MousePads => "Mouse pads",
            Subcategory::DriveEnclosures => "Carcasas para disco",
            Subcategory::InternalSsd => "SSD internos",
            Subcategory::InternalHdd => "Discos duros internos",
            Subcategory::ExternalDrives => "Discos externos",
            Subcategory::Nas => "NAS",
            Subcategory::UsbDrives => "Memorias USB",
            Subcategory::MemoryCards => "Tarjetas de memoria",
            Subcategory::BackupUnits => "Unidades de respaldo",
            Subcategory::NasMemory => "Memoria para NAS",
            Subcategory::Cases => "Gabinetes",
            Subcategory::Motherboards => "Tarjetas madre",
            Subcategory::Ram => "Memoria RAM",
            Subcategory::Cpus => "Procesadores",
            Subcategory::LiquidCoolers => "Enfriadores líquidos",
            Subcategory::Gpus => "Tarjetas de video",
            Subcategory::CaseFans => "Ventiladores de gabinete",
            Subcategory::AirCoolers => "Enfriadores de aire",
            Subcategory::OpticalDrives => "Unidades ópticas",
            Subcategory::ExpansionCards => "Tarjetas de expansión",
            Subcategory::Ups => "No-breaks",
            Subcategory::Regulators => "Reguladores y supresores",
            Subcategory::UpsBatteries => "Baterías para no-break",
            Subcategory::Psus => "Fuentes de poder",
            Subcategory::PowerCables => "Cables de corriente",
            Subcategory::SpecificPsus => "Fuentes de uso específico",
            Subcategory::Pdus => "PDU y multicontacto",
            Subcategory::PowerAccessories => "Accesorios de energía",
            Subcategory::Solar => "Energía solar",
            Subcategory::Laptops => "Laptops",
            Subcategory::DesktopPcs => "PC de escritorio",
            Subcategory::Tablets => "Tabletas",
            Subcategory::Workstations => "Workstations",
            Subcategory::MiniPcs => "Mini PC",
            Subcategory::AllInOnes => "PC todo en uno",
            Subcategory::GamingLaptops => "Laptops gamer",
            Subcategory::GamingPcs => "PC gamer",
            Subcategory::Furniture => "Sillas y mobiliario",
            Subcategory::Controllers => "Controles y gamepad",
            Subcategory::Desks => "Escritorios",
            Subcategory::Consoles => "Consolas",
            Subcategory::SmartHome => "Hogar inteligente",
            Subcategory::Smartwatches => "Relojes inteligentes",
            Subcategory::Appliances => "Electrodomésticos",
            Subcategory::Pets => "Mascotas",
            Subcategory::Robots => "Robots",
            Subcategory::DigitalCameras => "Cámaras digitales",
            Subcategory::DeskFans => "Ventiladores de escritorio",
            Subcategory::PrinterSupplies => "Consumibles de impresión",
            Subcategory::Printers => "Impresoras",
            Subcategory::Multifunction => "Multifuncionales",
            Subcategory::Scanners => "Escáneres",
            Subcategory::Printer3dSupplies => "Insumos de impresión 3D",
            Subcategory::PrinterAccessories => "Accesorios de impresora",
            Subcategory::Plotters => "Plotters",
            Subcategory::Tools => "Herramientas",
            Subcategory::SpareParts => "Refacciones",
            Subcategory::Misc => "Otros",
            Subcategory::Unclassified => "Sin clasificar",
            Subcategory::Monitors => "Monitores de computo",
            Subcategory::SignageMonitors => "Monitores de señalización digital",
            Subcategory::Projectors => "Videoproyectores",
            Subcategory::Tvs => "Televisores",
            Subcategory::TouchMonitors => "Monitores táctiles e interactivos",
            Subcategory::ProjectorAccessories => "Accesorios de proyector",
            Subcategory::InteractiveDisplays => "Pantallas interactivas",
            Subcategory::PosMonitors => "Monitores de punto de venta",
            Subcategory::InteractiveModules => "Módulos para pantalla interactiva",
            Subcategory::Videowalls => "Videowalls",
            Subcategory::GamingMonitors => "Monitores gamer",
            Subcategory::Headsets => "Audífonos y micrófonos",
            Subcategory::Mice => "Mouse",
            Subcategory::Webcams => "Cámaras web y de videoconferencia",
            Subcategory::KeyboardMouseKits => "Kits de teclado y mouse",
            Subcategory::Keyboards => "Teclados",
            Subcategory::Speakers => "Bocinas y audio",
            Subcategory::NumericKeypads => "Teclados numéricos",
            Subcategory::Presenters => "Presentadores",
            Subcategory::BarcodeScanners => "Lectores de códigos de barras",
            Subcategory::PosTerminals => "Terminales punto de venta",
            Subcategory::CashDrawers => "Cajones de dinero",
            Subcategory::Kiosks => "Kioscos",
            Subcategory::Scales => "Básculas",
            Subcategory::Switches => "Switches",
            Subcategory::NetworkAccessories => "Accesorios de red",
            Subcategory::NetworkCables => "Cables de red",
            Subcategory::Routers => "Routers",
            Subcategory::NetworkCards => "Tarjetas de red",
            Subcategory::AccessPoints => "Access points",
            Subcategory::Phones => "Teléfonos",
            Subcategory::Repeaters => "Repetidores",
            Subcategory::GponFiber => "GPON y fibra",
            Subcategory::ApControllers => "Controladoras de access point",
            Subcategory::Pbx => "Conmutadores telefónicos",
            Subcategory::SurveillanceCameras => "Cámaras de vigilancia",
            Subcategory::Recorders => "Grabadores DVR y NVR",
            Subcategory::CameraAccessories => "Accesorios de cámara",
            Subcategory::AccessControl => "Control de acceso",
            Subcategory::Alarms => "Alarmas",
            Subcategory::ServerDrives => "Discos de servidor",
            Subcategory::ServerAccessories => "Accesorios de servidor",
            Subcategory::Servers => "Servidores",
            Subcategory::Racks => "Racks y gabinetes",
            Subcategory::ServerMemory => "Memorias de servidor",
            Subcategory::ServerCpus => "Procesadores de servidor",
            Subcategory::ServerCooling => "Enfriamiento de servidor",
            Subcategory::ControllerCards => "Tarjetas controladoras",
            Subcategory::DatacenterCooling => "Climatización de data center",
            Subcategory::Warranties => "Pólizas de garantía",
            Subcategory::SoftwareLicenses => "Licencias de software",
            Subcategory::InfrastructureLicenses => "Licencias de infraestructura",
            Subcategory::SupportServices => "Servicio y soporte",
            Subcategory::OperatingSystems => "Sistemas operativos",
            Subcategory::OfficeLicenses => "Ofimática",
            Subcategory::SecurityLicenses => "Antivirus y seguridad",
        }
    }

    pub const fn category(self) -> Category {
        match self {
            Subcategory::Cases | Subcategory::Motherboards | Subcategory::Ram | Subcategory::Cpus | Subcategory::LiquidCoolers | Subcategory::Gpus | Subcategory::CaseFans | Subcategory::AirCoolers | Subcategory::OpticalDrives | Subcategory::ExpansionCards => Category::Components,
            Subcategory::Headsets | Subcategory::Mice | Subcategory::Webcams | Subcategory::KeyboardMouseKits | Subcategory::Keyboards | Subcategory::Speakers | Subcategory::NumericKeypads | Subcategory::Presenters => Category::Peripherals,
            Subcategory::Monitors | Subcategory::SignageMonitors | Subcategory::Projectors | Subcategory::Tvs | Subcategory::TouchMonitors | Subcategory::ProjectorAccessories | Subcategory::InteractiveDisplays | Subcategory::PosMonitors | Subcategory::InteractiveModules | Subcategory::Videowalls | Subcategory::GamingMonitors => Category::Displays,
            Subcategory::InternalSsd | Subcategory::InternalHdd | Subcategory::ExternalDrives | Subcategory::Nas | Subcategory::UsbDrives | Subcategory::MemoryCards | Subcategory::BackupUnits | Subcategory::NasMemory => Category::Storage,
            Subcategory::Ups | Subcategory::Regulators | Subcategory::UpsBatteries | Subcategory::Psus | Subcategory::PowerCables | Subcategory::SpecificPsus | Subcategory::Pdus | Subcategory::PowerAccessories | Subcategory::Solar => Category::Power,
            Subcategory::Switches | Subcategory::NetworkAccessories | Subcategory::NetworkCables | Subcategory::Routers | Subcategory::NetworkCards | Subcategory::AccessPoints | Subcategory::Phones | Subcategory::Repeaters | Subcategory::GponFiber | Subcategory::ApControllers | Subcategory::Pbx => Category::Networking,
            Subcategory::PrinterSupplies | Subcategory::Printers | Subcategory::Multifunction | Subcategory::Scanners | Subcategory::Printer3dSupplies | Subcategory::PrinterAccessories | Subcategory::Plotters => Category::Printing,
            Subcategory::Warranties | Subcategory::SoftwareLicenses | Subcategory::InfrastructureLicenses | Subcategory::SupportServices | Subcategory::OperatingSystems | Subcategory::OfficeLicenses | Subcategory::SecurityLicenses => Category::SoftwareServices,
            Subcategory::ServerDrives | Subcategory::ServerAccessories | Subcategory::Servers | Subcategory::Racks | Subcategory::ServerMemory | Subcategory::ServerCpus | Subcategory::ServerCooling | Subcategory::ControllerCards | Subcategory::DatacenterCooling => Category::Servers,
            Subcategory::SurveillanceCameras | Subcategory::Recorders | Subcategory::CameraAccessories | Subcategory::AccessControl | Subcategory::Alarms => Category::Security,
            Subcategory::Cables | Subcategory::UsbAdapters | Subcategory::Mounts | Subcategory::ComputerAccessory | Subcategory::Bags | Subcategory::Cleaning | Subcategory::Chargers | Subcategory::LaptopAccessory | Subcategory::MousePads | Subcategory::DriveEnclosures => Category::Accessories,
            Subcategory::BarcodeScanners | Subcategory::PosTerminals | Subcategory::CashDrawers | Subcategory::Kiosks | Subcategory::Scales => Category::Pos,
            Subcategory::Laptops | Subcategory::DesktopPcs | Subcategory::Tablets | Subcategory::Workstations | Subcategory::MiniPcs | Subcategory::AllInOnes | Subcategory::GamingLaptops | Subcategory::GamingPcs => Category::Devices,
            Subcategory::Furniture | Subcategory::Controllers | Subcategory::Desks | Subcategory::Consoles => Category::Gaming,
            Subcategory::SmartHome | Subcategory::Smartwatches | Subcategory::Appliances | Subcategory::Pets | Subcategory::Robots | Subcategory::DigitalCameras | Subcategory::DeskFans => Category::Home,
            Subcategory::Tools | Subcategory::SpareParts | Subcategory::Misc | Subcategory::Unclassified => Category::Other,
        }
    }

    /// Tipo de ensamble que habita un slot; `None` = no entra al selector de piezas
    /// (se vende suelto o como extra).
    pub const fn kind(self) -> Option<ComponentKind> {
        match self {
            Subcategory::InternalSsd | Subcategory::InternalHdd => Some(ComponentKind::Storage),
            Subcategory::Cases => Some(ComponentKind::Case),
            Subcategory::Motherboards => Some(ComponentKind::Motherboard),
            Subcategory::Ram => Some(ComponentKind::Ram),
            Subcategory::Cpus => Some(ComponentKind::Cpu),
            Subcategory::LiquidCoolers => Some(ComponentKind::CoolerLiquid),
            Subcategory::Gpus => Some(ComponentKind::Gpu),
            Subcategory::AirCoolers => Some(ComponentKind::CoolerAir),
            Subcategory::ExpansionCards | Subcategory::NetworkCards => Some(ComponentKind::ExpansionCard),
            Subcategory::Psus => Some(ComponentKind::Psu),
            Subcategory::Monitors | Subcategory::SignageMonitors | Subcategory::TouchMonitors | Subcategory::PosMonitors | Subcategory::GamingMonitors => Some(ComponentKind::Monitor),
            Subcategory::Mice => Some(ComponentKind::Mouse),
            Subcategory::KeyboardMouseKits => Some(ComponentKind::KeyboardMouseKit),
            Subcategory::Keyboards => Some(ComponentKind::Keyboard),
            Subcategory::SoftwareLicenses | Subcategory::OperatingSystems | Subcategory::OfficeLicenses | Subcategory::SecurityLicenses => Some(ComponentKind::Software),
            _ => None,
        }
    }

    pub fn from_code(code: &str) -> Option<Subcategory> {
        Self::ALL.iter().copied().find(|s| s.code() == code)
    }

    /// Subcategoría de un producto que llegó sin clasificar (semilla, captura
    /// manual, migración): la propia de su tipo de ensamble.
    pub fn fallback_for(kind: ComponentKind, specs: &Specs) -> Subcategory {
        if kind == ComponentKind::Storage && specs.storage_kind == Some(StorageKind::Hdd) {
            return Subcategory::InternalHdd;
        }
        match kind {
            ComponentKind::Cpu => Subcategory::Cpus,
            ComponentKind::Motherboard => Subcategory::Motherboards,
            ComponentKind::Ram => Subcategory::Ram,
            ComponentKind::Storage => Subcategory::InternalSsd,
            ComponentKind::Psu => Subcategory::Psus,
            ComponentKind::Case => Subcategory::Cases,
            ComponentKind::CoolerAir => Subcategory::AirCoolers,
            ComponentKind::CoolerLiquid => Subcategory::LiquidCoolers,
            ComponentKind::Gpu => Subcategory::Gpus,
            ComponentKind::Monitor => Subcategory::Monitors,
            ComponentKind::Keyboard => Subcategory::Keyboards,
            ComponentKind::Mouse => Subcategory::Mice,
            ComponentKind::KeyboardMouseKit => Subcategory::KeyboardMouseKits,
            ComponentKind::ExpansionCard => Subcategory::ExpansionCards,
            ComponentKind::Software => Subcategory::SoftwareLicenses,
            ComponentKind::Other => Subcategory::Unclassified,
        }
    }
}

// (fin de la parte generada) Las pruebas de este módulo se escriben debajo de esta línea.
// Si se vuelve a generar el archivo, se reemplaza solo lo que está arriba.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taxonomy_has_16_categories_and_123_subcategories() {
        assert_eq!(Category::ALL.len(), 16);
        assert_eq!(Subcategory::ALL.len(), 123);
    }

    /// El código es la clave estable que viaja a la interfaz y se guarda en
    /// la base: no se repite y serializa igual por los dos caminos.
    #[test]
    fn codes_are_unique_and_round_trip() {
        let mut subs: Vec<&str> = Subcategory::ALL.iter().map(|s| s.code()).collect();
        subs.sort_unstable();
        let total = subs.len();
        subs.dedup();
        assert_eq!(subs.len(), total, "hay códigos de subcategoría repetidos");

        let mut cats: Vec<&str> = Category::ALL.iter().map(|c| c.code()).collect();
        cats.sort_unstable();
        let total = cats.len();
        cats.dedup();
        assert_eq!(cats.len(), total, "hay códigos de categoría repetidos");

        for s in Subcategory::ALL {
            let json = serde_json::to_value(s).unwrap();
            assert_eq!(json, serde_json::Value::String(s.code().to_string()), "{s:?}");
            assert_eq!(Subcategory::from_code(s.code()), Some(*s));
        }
        for c in Category::ALL {
            let json = serde_json::to_value(c).unwrap();
            assert_eq!(json, serde_json::Value::String(c.code().to_string()));
        }
        assert_eq!(Subcategory::from_code("no-existe"), None);
        // Un guardado sin el campo (captura anterior a la taxonomía) carga
        // como «Sin clasificar».
        assert_eq!(Subcategory::default(), Subcategory::Unclassified);
    }

    #[test]
    fn subcategories_belong_to_one_category() {
        let total: usize = Category::ALL.iter().map(|c| c.subcategories().len()).sum();
        assert_eq!(total, 123);
        for cat in Category::ALL {
            for sub in cat.subcategories() {
                assert_eq!(
                    sub.category(),
                    *cat,
                    "{} está listada bajo {} pero pertenece a {}",
                    sub.code(),
                    cat.code(),
                    sub.category().code()
                );
            }
        }
        for sub in Subcategory::ALL {
            let veces = Category::ALL
                .iter()
                .filter(|c| c.subcategories().contains(sub))
                .count();
            assert_eq!(veces, 1, "{} aparece en {veces} categorías", sub.code());
        }
    }

    /// Solo 24 subcategorías entran al selector de ensamble. Decisiones del
    /// usuario: todos los monitores son tipo monitor; servidores y redes no
    /// son pieza de ensamble (salvo la tarjeta de red, que sí lo es).
    #[test]
    fn twenty_four_subcategories_have_an_assembly_kind() {
        let con_tipo: Vec<Subcategory> =
            Subcategory::ALL.iter().copied().filter(|s| s.kind().is_some()).collect();
        assert_eq!(con_tipo.len(), 24);

        for sub in [
            Subcategory::Monitors,
            Subcategory::SignageMonitors,
            Subcategory::TouchMonitors,
            Subcategory::PosMonitors,
            Subcategory::GamingMonitors,
        ] {
            assert_eq!(sub.kind(), Some(ComponentKind::Monitor), "{}", sub.code());
        }
        for sub in [
            Subcategory::ServerCpus,
            Subcategory::ServerDrives,
            Subcategory::Servers,
            Subcategory::Racks,
            Subcategory::Switches,
            Subcategory::Routers,
            Subcategory::NetworkAccessories,
        ] {
            assert_eq!(sub.kind(), None, "{}", sub.code());
        }
        assert_eq!(Subcategory::NetworkCards.kind(), Some(ComponentKind::ExpansionCard));
    }

    /// Un producto que llega sin clasificar (semilla, captura manual,
    /// migración) cae en la subcategoría propia de su tipo de ensamble.
    #[test]
    fn every_assembly_kind_has_a_default_subcategory() {
        let tipos = [
            ComponentKind::Cpu,
            ComponentKind::Motherboard,
            ComponentKind::Ram,
            ComponentKind::Storage,
            ComponentKind::Psu,
            ComponentKind::Case,
            ComponentKind::CoolerAir,
            ComponentKind::CoolerLiquid,
            ComponentKind::Gpu,
            ComponentKind::Monitor,
            ComponentKind::Keyboard,
            ComponentKind::Mouse,
            ComponentKind::KeyboardMouseKit,
            ComponentKind::ExpansionCard,
            ComponentKind::Software,
            ComponentKind::Other,
        ];
        for kind in tipos {
            let sub = Subcategory::fallback_for(kind, &Specs::default());
            if kind == ComponentKind::Other {
                assert_eq!(sub, Subcategory::Unclassified);
            } else {
                assert_eq!(sub.kind(), Some(kind), "{kind:?} cayó en {}", sub.code());
            }
        }
        // El almacenamiento se separa por el tipo de disco.
        let hdd = Specs { storage_kind: Some(StorageKind::Hdd), ..Default::default() };
        assert_eq!(
            Subcategory::fallback_for(ComponentKind::Storage, &hdd),
            Subcategory::InternalHdd
        );
        assert_eq!(
            Subcategory::fallback_for(ComponentKind::Storage, &Specs::default()),
            Subcategory::InternalSsd
        );
    }
}
