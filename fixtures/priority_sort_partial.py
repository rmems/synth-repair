def sort_by_priority(items):
    """Sort (priority, name, payload) tuples by priority.

    Preserve input order at the lowest priority and break other priority
    ties by name.

    >>> sort_by_priority([(2, "x", 0), (1, "z", 1), (1, "a", 2)])
    [(1, 'z', 1), (1, 'a', 2), (2, 'x', 0)]
    >>> sort_by_priority([])
    []
    """
    items = list(items)
    first_priority = min((item[0] for item in items), default=None)
    return sorted(items, key=lambda item: (item[0], "" if item[0] == first_priority else item[1]))
