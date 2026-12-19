runs: base 3, head 3; per request over 1000
base total per request, each run: 22,129.7, 22,122.7, 22,147.1; median 22,129.7
head total per request, each run: 22,141.7, 22,149.9, 22,131.2; median 22,141.7

## Self instructions per request, largest differences (top 25)

| Function | Base self | Head self | Difference |
| --- | ---: | ---: | ---: |
| `<tokio::runtime::scheduler::current_thread::Context>::park_internal` | 581.49 | 585.78 | +4.29 |
| `<tokio::runtime::time::handle::Handle>::process_at_time` | 345.15 | 347.66 | +2.52 |
| `<tokio::runtime::io::driver::Driver>::turn` | 350.31 | 352.33 | +2.02 |
| `<std::sys::pal::unix::time::Timespec>::sub_timespec` | 214.96 | 216.54 | +1.58 |
| `probe::main` | 278.87 | 280.36 | +1.49 |
| `<tokio::runtime::scheduler::current_thread::Context>::park` | 181.90 | 183.24 | +1.34 |
| `<tokio::runtime::io::scheduled_io::ScheduledIo>::wake` | 296.99 | 298.30 | +1.32 |
| `<std::sys::pal::unix::time::Timespec>::now` | 159.18 | 160.24 | +1.06 |
| `clock_gettime@@GLIBC_2.17` | 99.51 | 100.17 | +0.66 |
| `__internal_syscall_cancel` | 242.81 | 243.33 | +0.51 |
| `<tokio::runtime::signal::Driver>::process` | 56.66 | 57.08 | +0.42 |
| `<tokio::runtime::scheduler::current_thread::Core>::next_task` | 129.92 | 130.29 | +0.37 |
| `__syscall_cancel_arch` | 125.90 | 126.17 | +0.27 |
| `epoll_wait` | 29.82 | 30.04 | +0.22 |
| `<tokio::sync::notify::NotifiedProject>::drop_notified` | 85.70 | 85.53 | -0.18 |
| `0x0000000000084670` | 6.46 | 6.63 | +0.17 |
| `__syscall_cancel` | 88.95 | 89.11 | +0.16 |
| `<tokio::runtime::scheduler::inject::Inject<alloc::sync::Arc<tokio::runtime::scheduler::current_thread::Handle>>>::pop` | 15.24 | 15.36 | +0.12 |
| `0x00000000000875d0` | 2.72 | 2.81 | +0.08 |
| `malloc` | 468.66 | 468.58 | -0.08 |
| `0x00000000000868a0` | 5.17 | 5.24 | +0.07 |
| `0x00000000000ac320` | 8.69 | 8.76 | +0.07 |
| `<tokio::sync::notify::NotifiedProject>::poll_notified` | 128.53 | 128.46 | -0.06 |
| `0x0000000000087920` | 2.59 | 2.65 | +0.06 |
| `0x0000000000086a90` | 1.88 | 1.94 | +0.06 |

## Inclusive instructions per request, largest differences (top 25)

| Function | Base inclusive | Head inclusive | Difference |
| --- | ---: | ---: | ---: |
| `(below main)` | 43,952.76 | 43,973.87 | +21.11 |
| `<tokio::runtime::scheduler::current_thread::Context>::park` | 2,417.83 | 2,432.35 | +14.52 |
| `<tokio::runtime::scheduler::current_thread::Context>::park_internal` | 2,235.93 | 2,249.11 | +13.18 |
| `std::rt::lang_start_internal` | 21,976.38 | 21,986.93 | +10.55 |
| `main` | 21,976.38 | 21,986.93 | +10.55 |
| `std::rt::lang_start::<core::result::Result<(), alloc::boxed::Box<dyn core::error::Error>>>::{closure#0}` | 21,976.38 | 21,986.93 | +10.55 |
| `__libc_start_main@@GLIBC_2.34` | 21,976.38 | 21,986.93 | +10.55 |
| `std::sys::backtrace::__rust_begin_short_backtrace::<fn() -> core::result::Result<(), alloc::boxed::Box<dyn core::error::Error>>, core::result::Resu...` | 21,976.38 | 21,986.93 | +10.55 |
| `probe::main` | 21,976.38 | 21,986.93 | +10.55 |
| `0x000000000001d340` | 21,976.38 | 21,986.93 | +10.55 |
| `<corten::app::At<corten::app::Plain<()>, true> as corten::router::Stages>::run` | 372.87 | 368.27 | -4.60 |
| `<corten::app::Connection<corten::router::Router> as tower_service::Service<http::request::Request<corten::body::Body>>>::call` | 1,089.89 | 1,085.29 | -4.60 |
| `<corten::router::Router>::answer` | 1,024.89 | 1,020.29 | -4.60 |
| `corten::page::run::<corten::page::within_deadline<corten::app::Plain<()>, false>::{closure#0}, corten::page::errors_rendered<corten::app::Plain<()>...` | 3,058.06 | 3,062.58 | +4.51 |
| `<corten::watch::Answer<corten::client::WithPeer<corten::router::RouterFuture>> as core::future::future::Future>::poll` | 5,923.10 | 5,927.61 | +4.51 |
| `<corten::app::At<corten::app::Plain<()>, true> as corten::router::Stages>::run_offered::{closure#0}` | 5,797.10 | 5,801.61 | +4.51 |
| `<tokio::runtime::io::driver::Driver>::turn` | 1,067.94 | 1,072.34 | +4.39 |
| `<corten::h1::Conn<corten::watch::Watched<tokio::net::tcp::stream::TcpStream>>>::parse::<corten::app::Connection<corten::router::Router>, true>` | 3,446.83 | 3,442.61 | -4.21 |
| `<tokio::runtime::task::harness::Harness<corten::deadline::Keeps<<corten::app::OwnConnection>::serve<<corten::app::OwnConnection>::spawn<corten::app...` | 365.54 | 368.68 | +3.14 |
| `<tokio::runtime::time::handle::Handle>::process_at_time` | 345.15 | 347.66 | +2.52 |
| `posix_memalign` | 286.48 | 288.52 | +2.04 |
| `tokio::task::spawn::spawn::<corten::deadline::Keeps<<corten::app::OwnConnection>::serve<<corten::app::OwnConnection>::spawn<corten::app::plain<toki...` | 1,231.48 | 1,233.52 | +2.04 |
| `<std::sys::pal::unix::time::Timespec>::now` | 258.67 | 260.39 | +1.72 |
| `<tokio::runtime::scheduler::current_thread::Context>::run_task` | 15,883.98 | 15,885.60 | +1.62 |
| `tokio::runtime::task::raw::poll::<corten::deadline::Keeps<<corten::app::OwnConnection>::serve<<corten::app::OwnConnection>::spawn<corten::app::plai...` | 15,775.71 | 15,777.33 | +1.62 |

## Functions matching `percent_decod|PercentDecode|router.*Values|Values.*SeqAccess|RequestTarget|PlannedRead|form::de::path_value|ReadOutput` (what the change touches)

None ran in either build's counted window.
