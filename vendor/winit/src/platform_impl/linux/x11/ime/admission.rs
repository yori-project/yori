use super::service::Budget;

pub(crate) enum Progress {
    Quiescent,
    Yield,
    Exited,
}

pub(crate) trait NativeDrain {
    type Event;

    fn exiting(&self) -> bool;
    fn service(&mut self, budget: &mut Budget) -> Progress;
    fn dequeue(&mut self) -> Option<Self::Event>;
    fn dispatch(&mut self, event: Self::Event);
    fn wake(&self);
}

pub(crate) fn drain(driver: &mut impl NativeDrain) {
    let mut budget = Budget::new();
    loop {
        if driver.exiting() {
            return;
        }
        match driver.service(&mut budget) {
            Progress::Quiescent => (),
            Progress::Yield => {
                driver.wake();
                return;
            }
            Progress::Exited => return,
        }
        if driver.exiting() {
            return;
        }
        let Some(event) = driver.dequeue() else { return };
        driver.dispatch(event);
    }
}
