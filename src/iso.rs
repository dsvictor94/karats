//! ISO 4217 alphabetic codes and minor-unit scales.
//!
//! Enabled with the `iso` feature (on by default). Each row is a zero-sized
//! [`define_currency!`](crate::define_currency) marker (code and scale only). These
//! markers form [`ALL`], the default global registry until `set_registry`
//! installs another table. [`ALL`] is checked at compile time for unique codes.
//!
//! The set matches the current official ISO 4217 **List One** rule: every entry
//! that defines a minor unit, including national currencies, regional units,
//! and funds (for example `CLF`, `MXV`, `USN`). Withdrawn List One codes are
//! omitted (`ANG`, `BGN`, `ZWL` were removed in favour of `XCG`, `RON`, and
//! `ZWG` respectively).
//!
//! Excluded on purpose: precious metals (`XAU`, `XAG`, `XPD`, `XPT`), special
//! codes without a minor unit (`XDR`, `XTS`, `XXX`, basket codes `XBA`–`XBD`,
//! `XSU`, `XUA`), and other List One rows marked N.A. for the minor unit.
//!
//! Marker names are the code in type case (`Usd` for `USD`, `Htg` for `HTG`).
//! `Try` is the marker for `TRY` because `try` is a keyword. `All` is the
//! marker for `ALL`.
//!
//! ```
//! use karats::{Bhd, Jpy, Money, StaticCurrency, Usd};
//!
//! assert_eq!(Usd::INFO.scale(), 2);
//! assert_eq!(Jpy::INFO.scale(), 0);
//! assert_eq!(Bhd::INFO.scale(), 3);
//! assert_eq!(Money::<Jpy>::from_major(500).raw(), 500);
//! assert_eq!(Money::<Bhd>::from_major(1).raw(), 1_000);
//! ```

#![allow(dead_code)]

use crate::{Currency, StaticCurrency, define_currency};

define_currency!(Aed, "AED", 2);
define_currency!(Afn, "AFN", 2);
define_currency!(
    #[doc = "Albanian lek (ISO code `ALL`; the marker name is `All`)."]
    All,
    "ALL",
    2
);
define_currency!(Amd, "AMD", 2);
define_currency!(Aoa, "AOA", 2);
define_currency!(Ars, "ARS", 2);
define_currency!(Aud, "AUD", 2);
define_currency!(Awg, "AWG", 2);
define_currency!(Azn, "AZN", 2);
define_currency!(Bam, "BAM", 2);
define_currency!(Bbd, "BBD", 2);
define_currency!(Bdt, "BDT", 2);
define_currency!(Bhd, "BHD", 3);
define_currency!(Bif, "BIF", 0);
define_currency!(Bmd, "BMD", 2);
define_currency!(Bnd, "BND", 2);
define_currency!(Bob, "BOB", 2);
define_currency!(Bov, "BOV", 2);
define_currency!(Brl, "BRL", 2);
define_currency!(Bsd, "BSD", 2);
define_currency!(Btn, "BTN", 2);
define_currency!(Bwp, "BWP", 2);
define_currency!(Byn, "BYN", 2);
define_currency!(Bzd, "BZD", 2);
define_currency!(Cad, "CAD", 2);
define_currency!(Cdf, "CDF", 2);
define_currency!(Che, "CHE", 2);
define_currency!(Chf, "CHF", 2);
define_currency!(Chw, "CHW", 2);
define_currency!(Clf, "CLF", 4);
define_currency!(Clp, "CLP", 0);
define_currency!(Cny, "CNY", 2);
define_currency!(Cop, "COP", 2);
define_currency!(Cou, "COU", 2);
define_currency!(Crc, "CRC", 2);
define_currency!(Cup, "CUP", 2);
define_currency!(Cve, "CVE", 2);
define_currency!(Czk, "CZK", 2);
define_currency!(Djf, "DJF", 0);
define_currency!(Dkk, "DKK", 2);
define_currency!(Dop, "DOP", 2);
define_currency!(Dzd, "DZD", 2);
define_currency!(Egp, "EGP", 2);
define_currency!(Ern, "ERN", 2);
define_currency!(Etb, "ETB", 2);
define_currency!(Eur, "EUR", 2);
define_currency!(Fjd, "FJD", 2);
define_currency!(Fkp, "FKP", 2);
define_currency!(Gbp, "GBP", 2);
define_currency!(Gel, "GEL", 2);
define_currency!(Ghs, "GHS", 2);
define_currency!(Gip, "GIP", 2);
define_currency!(Gmd, "GMD", 2);
define_currency!(Gnf, "GNF", 0);
define_currency!(Gtq, "GTQ", 2);
define_currency!(Gyd, "GYD", 2);
define_currency!(Hkd, "HKD", 2);
define_currency!(Hnl, "HNL", 2);
define_currency!(Htg, "HTG", 2);
define_currency!(Huf, "HUF", 2);
define_currency!(Idr, "IDR", 2);
define_currency!(Ils, "ILS", 2);
define_currency!(Inr, "INR", 2);
define_currency!(Iqd, "IQD", 3);
define_currency!(Irr, "IRR", 2);
define_currency!(Isk, "ISK", 0);
define_currency!(Jmd, "JMD", 2);
define_currency!(Jod, "JOD", 3);
define_currency!(Jpy, "JPY", 0);
define_currency!(Kes, "KES", 2);
define_currency!(Kgs, "KGS", 2);
define_currency!(Khr, "KHR", 2);
define_currency!(Kmf, "KMF", 0);
define_currency!(Kpw, "KPW", 2);
define_currency!(Krw, "KRW", 0);
define_currency!(Kwd, "KWD", 3);
define_currency!(Kyd, "KYD", 2);
define_currency!(Kzt, "KZT", 2);
define_currency!(Lak, "LAK", 2);
define_currency!(Lbp, "LBP", 2);
define_currency!(Lkr, "LKR", 2);
define_currency!(Lrd, "LRD", 2);
define_currency!(Lsl, "LSL", 2);
define_currency!(Lyd, "LYD", 3);
define_currency!(Mad, "MAD", 2);
define_currency!(Mdl, "MDL", 2);
define_currency!(Mga, "MGA", 2);
define_currency!(Mkd, "MKD", 2);
define_currency!(Mmk, "MMK", 2);
define_currency!(Mnt, "MNT", 2);
define_currency!(Mop, "MOP", 2);
define_currency!(Mru, "MRU", 2);
define_currency!(Mur, "MUR", 2);
define_currency!(Mvr, "MVR", 2);
define_currency!(Mwk, "MWK", 2);
define_currency!(Mxn, "MXN", 2);
define_currency!(Mxv, "MXV", 2);
define_currency!(Myr, "MYR", 2);
define_currency!(Mzn, "MZN", 2);
define_currency!(Nad, "NAD", 2);
define_currency!(Ngn, "NGN", 2);
define_currency!(Nio, "NIO", 2);
define_currency!(Nok, "NOK", 2);
define_currency!(Npr, "NPR", 2);
define_currency!(Nzd, "NZD", 2);
define_currency!(Omr, "OMR", 3);
define_currency!(Pab, "PAB", 2);
define_currency!(Pen, "PEN", 2);
define_currency!(Pgk, "PGK", 2);
define_currency!(Php, "PHP", 2);
define_currency!(Pkr, "PKR", 2);
define_currency!(Pln, "PLN", 2);
define_currency!(Pyg, "PYG", 0);
define_currency!(Qar, "QAR", 2);
define_currency!(Ron, "RON", 2);
define_currency!(Rsd, "RSD", 2);
define_currency!(Rub, "RUB", 2);
define_currency!(Rwf, "RWF", 0);
define_currency!(Sar, "SAR", 2);
define_currency!(Sbd, "SBD", 2);
define_currency!(Scr, "SCR", 2);
define_currency!(Sdg, "SDG", 2);
define_currency!(Sek, "SEK", 2);
define_currency!(Sgd, "SGD", 2);
define_currency!(Shp, "SHP", 2);
define_currency!(Sle, "SLE", 2);
define_currency!(Sos, "SOS", 2);
define_currency!(Srd, "SRD", 2);
define_currency!(Ssp, "SSP", 2);
define_currency!(Stn, "STN", 2);
define_currency!(Svc, "SVC", 2);
define_currency!(Syp, "SYP", 2);
define_currency!(Szl, "SZL", 2);
define_currency!(Thb, "THB", 2);
define_currency!(Tjs, "TJS", 2);
define_currency!(Tmt, "TMT", 2);
define_currency!(Tnd, "TND", 3);
define_currency!(Top, "TOP", 2);
define_currency!(
    #[doc = "Turkish lira (ISO code `TRY`; the marker name is `Try`)."]
    Try,
    "TRY",
    2
);
define_currency!(Ttd, "TTD", 2);
define_currency!(Twd, "TWD", 2);
define_currency!(Tzs, "TZS", 2);
define_currency!(Uah, "UAH", 2);
define_currency!(Ugx, "UGX", 0);
define_currency!(Usd, "USD", 2);
define_currency!(Usn, "USN", 2);
define_currency!(Uyi, "UYI", 0);
define_currency!(Uyu, "UYU", 2);
define_currency!(Uyw, "UYW", 4);
define_currency!(Uzs, "UZS", 2);
define_currency!(Ved, "VED", 2);
define_currency!(Ves, "VES", 2);
define_currency!(Vnd, "VND", 0);
define_currency!(Vuv, "VUV", 0);
define_currency!(Wst, "WST", 2);
define_currency!(Xad, "XAD", 2);
define_currency!(Xaf, "XAF", 0);
define_currency!(Xcd, "XCD", 2);
define_currency!(Xcg, "XCG", 2);
define_currency!(Xof, "XOF", 0);
define_currency!(Xpf, "XPF", 0);
define_currency!(Yer, "YER", 2);
define_currency!(Zar, "ZAR", 2);
define_currency!(Zmw, "ZMW", 2);
define_currency!(Zwg, "ZWG", 2);

/// All built-in ISO 4217 markers (see module docs). Default registry with `iso`.
pub const ALL: &[&Currency<'static>] = &[
    Aed::INFO,
    Afn::INFO,
    All::INFO,
    Amd::INFO,
    Aoa::INFO,
    Ars::INFO,
    Aud::INFO,
    Awg::INFO,
    Azn::INFO,
    Bam::INFO,
    Bbd::INFO,
    Bdt::INFO,
    Bhd::INFO,
    Bif::INFO,
    Bmd::INFO,
    Bnd::INFO,
    Bob::INFO,
    Bov::INFO,
    Brl::INFO,
    Bsd::INFO,
    Btn::INFO,
    Bwp::INFO,
    Byn::INFO,
    Bzd::INFO,
    Cad::INFO,
    Cdf::INFO,
    Che::INFO,
    Chf::INFO,
    Chw::INFO,
    Clf::INFO,
    Clp::INFO,
    Cny::INFO,
    Cop::INFO,
    Cou::INFO,
    Crc::INFO,
    Cup::INFO,
    Cve::INFO,
    Czk::INFO,
    Djf::INFO,
    Dkk::INFO,
    Dop::INFO,
    Dzd::INFO,
    Egp::INFO,
    Ern::INFO,
    Etb::INFO,
    Eur::INFO,
    Fjd::INFO,
    Fkp::INFO,
    Gbp::INFO,
    Gel::INFO,
    Ghs::INFO,
    Gip::INFO,
    Gmd::INFO,
    Gnf::INFO,
    Gtq::INFO,
    Gyd::INFO,
    Hkd::INFO,
    Hnl::INFO,
    Htg::INFO,
    Huf::INFO,
    Idr::INFO,
    Ils::INFO,
    Inr::INFO,
    Iqd::INFO,
    Irr::INFO,
    Isk::INFO,
    Jmd::INFO,
    Jod::INFO,
    Jpy::INFO,
    Kes::INFO,
    Kgs::INFO,
    Khr::INFO,
    Kmf::INFO,
    Kpw::INFO,
    Krw::INFO,
    Kwd::INFO,
    Kyd::INFO,
    Kzt::INFO,
    Lak::INFO,
    Lbp::INFO,
    Lkr::INFO,
    Lrd::INFO,
    Lsl::INFO,
    Lyd::INFO,
    Mad::INFO,
    Mdl::INFO,
    Mga::INFO,
    Mkd::INFO,
    Mmk::INFO,
    Mnt::INFO,
    Mop::INFO,
    Mru::INFO,
    Mur::INFO,
    Mvr::INFO,
    Mwk::INFO,
    Mxn::INFO,
    Mxv::INFO,
    Myr::INFO,
    Mzn::INFO,
    Nad::INFO,
    Ngn::INFO,
    Nio::INFO,
    Nok::INFO,
    Npr::INFO,
    Nzd::INFO,
    Omr::INFO,
    Pab::INFO,
    Pen::INFO,
    Pgk::INFO,
    Php::INFO,
    Pkr::INFO,
    Pln::INFO,
    Pyg::INFO,
    Qar::INFO,
    Ron::INFO,
    Rsd::INFO,
    Rub::INFO,
    Rwf::INFO,
    Sar::INFO,
    Sbd::INFO,
    Scr::INFO,
    Sdg::INFO,
    Sek::INFO,
    Sgd::INFO,
    Shp::INFO,
    Sle::INFO,
    Sos::INFO,
    Srd::INFO,
    Ssp::INFO,
    Stn::INFO,
    Svc::INFO,
    Syp::INFO,
    Szl::INFO,
    Thb::INFO,
    Tjs::INFO,
    Tmt::INFO,
    Tnd::INFO,
    Top::INFO,
    Try::INFO,
    Ttd::INFO,
    Twd::INFO,
    Tzs::INFO,
    Uah::INFO,
    Ugx::INFO,
    Usd::INFO,
    Usn::INFO,
    Uyi::INFO,
    Uyu::INFO,
    Uyw::INFO,
    Uzs::INFO,
    Ved::INFO,
    Ves::INFO,
    Vnd::INFO,
    Vuv::INFO,
    Wst::INFO,
    Xad::INFO,
    Xaf::INFO,
    Xcd::INFO,
    Xcg::INFO,
    Xof::INFO,
    Xpf::INFO,
    Yer::INFO,
    Zar::INFO,
    Zmw::INFO,
    Zwg::INFO,
];

const fn marker_listed(info: &'static Currency<'static>) -> bool {
    let mut i = 0;
    while i < ALL.len() {
        let row = ALL[i];
        if row.scale() == info.scale() && crate::__private::const_eq_str(row.code(), info.code()) {
            return true;
        }
        i += 1;
    }
    false
}

// Duplicate ISO codes would be a crate bug; checked at compile time.
const _: () = {
    crate::registry::assert_table_unique(ALL);
    assert!(ALL.len() == 165);
    assert!(marker_listed(Aed::INFO));
    assert!(marker_listed(Afn::INFO));
    assert!(marker_listed(All::INFO));
    assert!(marker_listed(Amd::INFO));
    assert!(marker_listed(Aoa::INFO));
    assert!(marker_listed(Ars::INFO));
    assert!(marker_listed(Aud::INFO));
    assert!(marker_listed(Awg::INFO));
    assert!(marker_listed(Azn::INFO));
    assert!(marker_listed(Bam::INFO));
    assert!(marker_listed(Bbd::INFO));
    assert!(marker_listed(Bdt::INFO));
    assert!(marker_listed(Bhd::INFO));
    assert!(marker_listed(Bif::INFO));
    assert!(marker_listed(Bmd::INFO));
    assert!(marker_listed(Bnd::INFO));
    assert!(marker_listed(Bob::INFO));
    assert!(marker_listed(Bov::INFO));
    assert!(marker_listed(Brl::INFO));
    assert!(marker_listed(Bsd::INFO));
    assert!(marker_listed(Btn::INFO));
    assert!(marker_listed(Bwp::INFO));
    assert!(marker_listed(Byn::INFO));
    assert!(marker_listed(Bzd::INFO));
    assert!(marker_listed(Cad::INFO));
    assert!(marker_listed(Cdf::INFO));
    assert!(marker_listed(Che::INFO));
    assert!(marker_listed(Chf::INFO));
    assert!(marker_listed(Chw::INFO));
    assert!(marker_listed(Clf::INFO));
    assert!(marker_listed(Clp::INFO));
    assert!(marker_listed(Cny::INFO));
    assert!(marker_listed(Cop::INFO));
    assert!(marker_listed(Cou::INFO));
    assert!(marker_listed(Crc::INFO));
    assert!(marker_listed(Cup::INFO));
    assert!(marker_listed(Cve::INFO));
    assert!(marker_listed(Czk::INFO));
    assert!(marker_listed(Djf::INFO));
    assert!(marker_listed(Dkk::INFO));
    assert!(marker_listed(Dop::INFO));
    assert!(marker_listed(Dzd::INFO));
    assert!(marker_listed(Egp::INFO));
    assert!(marker_listed(Ern::INFO));
    assert!(marker_listed(Etb::INFO));
    assert!(marker_listed(Eur::INFO));
    assert!(marker_listed(Fjd::INFO));
    assert!(marker_listed(Fkp::INFO));
    assert!(marker_listed(Gbp::INFO));
    assert!(marker_listed(Gel::INFO));
    assert!(marker_listed(Ghs::INFO));
    assert!(marker_listed(Gip::INFO));
    assert!(marker_listed(Gmd::INFO));
    assert!(marker_listed(Gnf::INFO));
    assert!(marker_listed(Gtq::INFO));
    assert!(marker_listed(Gyd::INFO));
    assert!(marker_listed(Hkd::INFO));
    assert!(marker_listed(Hnl::INFO));
    assert!(marker_listed(Htg::INFO));
    assert!(marker_listed(Huf::INFO));
    assert!(marker_listed(Idr::INFO));
    assert!(marker_listed(Ils::INFO));
    assert!(marker_listed(Inr::INFO));
    assert!(marker_listed(Iqd::INFO));
    assert!(marker_listed(Irr::INFO));
    assert!(marker_listed(Isk::INFO));
    assert!(marker_listed(Jmd::INFO));
    assert!(marker_listed(Jod::INFO));
    assert!(marker_listed(Jpy::INFO));
    assert!(marker_listed(Kes::INFO));
    assert!(marker_listed(Kgs::INFO));
    assert!(marker_listed(Khr::INFO));
    assert!(marker_listed(Kmf::INFO));
    assert!(marker_listed(Kpw::INFO));
    assert!(marker_listed(Krw::INFO));
    assert!(marker_listed(Kwd::INFO));
    assert!(marker_listed(Kyd::INFO));
    assert!(marker_listed(Kzt::INFO));
    assert!(marker_listed(Lak::INFO));
    assert!(marker_listed(Lbp::INFO));
    assert!(marker_listed(Lkr::INFO));
    assert!(marker_listed(Lrd::INFO));
    assert!(marker_listed(Lsl::INFO));
    assert!(marker_listed(Lyd::INFO));
    assert!(marker_listed(Mad::INFO));
    assert!(marker_listed(Mdl::INFO));
    assert!(marker_listed(Mga::INFO));
    assert!(marker_listed(Mkd::INFO));
    assert!(marker_listed(Mmk::INFO));
    assert!(marker_listed(Mnt::INFO));
    assert!(marker_listed(Mop::INFO));
    assert!(marker_listed(Mru::INFO));
    assert!(marker_listed(Mur::INFO));
    assert!(marker_listed(Mvr::INFO));
    assert!(marker_listed(Mwk::INFO));
    assert!(marker_listed(Mxn::INFO));
    assert!(marker_listed(Mxv::INFO));
    assert!(marker_listed(Myr::INFO));
    assert!(marker_listed(Mzn::INFO));
    assert!(marker_listed(Nad::INFO));
    assert!(marker_listed(Ngn::INFO));
    assert!(marker_listed(Nio::INFO));
    assert!(marker_listed(Nok::INFO));
    assert!(marker_listed(Npr::INFO));
    assert!(marker_listed(Nzd::INFO));
    assert!(marker_listed(Omr::INFO));
    assert!(marker_listed(Pab::INFO));
    assert!(marker_listed(Pen::INFO));
    assert!(marker_listed(Pgk::INFO));
    assert!(marker_listed(Php::INFO));
    assert!(marker_listed(Pkr::INFO));
    assert!(marker_listed(Pln::INFO));
    assert!(marker_listed(Pyg::INFO));
    assert!(marker_listed(Qar::INFO));
    assert!(marker_listed(Ron::INFO));
    assert!(marker_listed(Rsd::INFO));
    assert!(marker_listed(Rub::INFO));
    assert!(marker_listed(Rwf::INFO));
    assert!(marker_listed(Sar::INFO));
    assert!(marker_listed(Sbd::INFO));
    assert!(marker_listed(Scr::INFO));
    assert!(marker_listed(Sdg::INFO));
    assert!(marker_listed(Sek::INFO));
    assert!(marker_listed(Sgd::INFO));
    assert!(marker_listed(Shp::INFO));
    assert!(marker_listed(Sle::INFO));
    assert!(marker_listed(Sos::INFO));
    assert!(marker_listed(Srd::INFO));
    assert!(marker_listed(Ssp::INFO));
    assert!(marker_listed(Stn::INFO));
    assert!(marker_listed(Svc::INFO));
    assert!(marker_listed(Syp::INFO));
    assert!(marker_listed(Szl::INFO));
    assert!(marker_listed(Thb::INFO));
    assert!(marker_listed(Tjs::INFO));
    assert!(marker_listed(Tmt::INFO));
    assert!(marker_listed(Tnd::INFO));
    assert!(marker_listed(Top::INFO));
    assert!(marker_listed(Try::INFO));
    assert!(marker_listed(Ttd::INFO));
    assert!(marker_listed(Twd::INFO));
    assert!(marker_listed(Tzs::INFO));
    assert!(marker_listed(Uah::INFO));
    assert!(marker_listed(Ugx::INFO));
    assert!(marker_listed(Usd::INFO));
    assert!(marker_listed(Usn::INFO));
    assert!(marker_listed(Uyi::INFO));
    assert!(marker_listed(Uyu::INFO));
    assert!(marker_listed(Uyw::INFO));
    assert!(marker_listed(Uzs::INFO));
    assert!(marker_listed(Ved::INFO));
    assert!(marker_listed(Ves::INFO));
    assert!(marker_listed(Vnd::INFO));
    assert!(marker_listed(Vuv::INFO));
    assert!(marker_listed(Wst::INFO));
    assert!(marker_listed(Xad::INFO));
    assert!(marker_listed(Xaf::INFO));
    assert!(marker_listed(Xcd::INFO));
    assert!(marker_listed(Xcg::INFO));
    assert!(marker_listed(Xof::INFO));
    assert!(marker_listed(Xpf::INFO));
    assert!(marker_listed(Yer::INFO));
    assert!(marker_listed(Zar::INFO));
    assert!(marker_listed(Zmw::INFO));
    assert!(marker_listed(Zwg::INFO));
};
