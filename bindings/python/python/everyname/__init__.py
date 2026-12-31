"""Stores personal names from any culture unchanged and searchable."""
from ._errors import InvalidName
from ._everyname import KEY_VERSION, PersonName

__all__ = ["KEY_VERSION", "InvalidName", "PersonName"]
