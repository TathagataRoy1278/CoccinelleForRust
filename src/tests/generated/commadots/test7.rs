fn main() {
    receiver.send(1, 2, wrap(3));
    receiver.send(4, plain(5));
}
