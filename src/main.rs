use eco_transport_workload_scheduler::{Item, select};

fn main() {
    let items = [
        Item {
            id: "primary".into(),
            priority: 5,
            active: true,
        },
        Item {
            id: "secondary".into(),
            priority: 2,
            active: true,
        },
    ];
    match select(&items, 1) {
        Ok(selection) => println!("Passenger transport: {:?}", selection.selected),
        Err(error) => {
            eprintln!("selection failed: {error:?}");
            std::process::exit(1);
        }
    }
}
