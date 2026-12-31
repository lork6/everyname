class InvalidName(ValueError):
    """The text cannot be stored as a name. `code` says why; the name itself is never included."""

    def __init__(self, code: str):
        super().__init__(code)
        self.code = code
