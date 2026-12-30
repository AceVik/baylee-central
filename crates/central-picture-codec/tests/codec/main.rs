//! The picture worker's codecs against valid and hostile files on every
//! input path (`docs/accounts/profile-pictures.md` §"Tests"), and the worker binary
//! behind the service's own client. Every file is synthetic.
#![forbid(unsafe_code)]

mod animations;
mod avif;
mod formats;
mod mutations;
mod pngs;
mod rasters;
mod sequences;
mod support;
mod svg;
mod worker;
