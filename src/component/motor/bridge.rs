use crate::component::motor::MotorIo;

pub struct MotorBridge<IO>
where
    IO: MotorIo,
{
    forward_pin: IO,
    backward_pin: IO,
}

impl<IO> MotorBridge<IO>
where
    IO: MotorIo,
{
    pub fn new(forward_pin: IO, backward_pin: IO) -> Self {
        Self {
            forward_pin,
            backward_pin,
        }
    }

    pub fn set_direction(&mut self, forward: bool) {
        self.forward_pin.write(forward);
        self.backward_pin.write(!forward);
    }
}
