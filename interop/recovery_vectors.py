"""Deterministic synthetic recovery/1 wire transcript. No provider code."""
from wire import compact, digest, identity, sign


def key(i):
    return dict(id=[i]*16, seed=[i+100]*32)


def transcript():
    service, admin, writer, reader, recipient = map(key, range(1, 6))
    provider = identity(service)
    terms = dict(method="possession/1", seconds=300, retention=31536000,
                 limit=245760, capacity=67108864, fee=0)
    agreement = [20]*16
    attempt = [21]*16
    rows = []

    def exchange(who, action, result):
        scope = None if action == "DescribeRecovery" else agreement
        request = sign(who, "recovery/request/1",
                       dict(id=[len(rows)+30]*16, provider=provider, agreement=scope, action=action))
        response = sign(service, "recovery/reply/1", dict(request=digest(compact(request)),
                                                        agreement=scope, outcome=result))
        rows.append([request, response])

    exchange(admin, "DescribeRecovery", {"Offer": terms})
    enroll = dict(terms=terms, writer=identity(writer), authorities=[identity(reader)])
    exchange(admin, {"EnrollRecovery": enroll}, {"Enrolled": enroll})
    data = list(b"synthetic")
    copy = dict(version=1, predecessor=None, digest=digest(bytes(data)), length=len(data))
    receipt = sign(service, "recovery/receipt/1", dict(agreement=agreement, **copy,
                                                      retain_through=1831536000))
    exchange(writer, {"StoreSnapshot": dict(**copy, data=data)}, {"Stored": receipt})
    exchange(reader, "GetStatus", {"Current": dict(latest=receipt, available=True,
                                                   pending=[], revoked=[])})
    begin = dict(version=1, recipient=identity(recipient))
    deadline = 1800000300
    challenge = sign(service, "recovery/challenge/1",
                     dict(agreement=agreement, attempt=attempt, authority=identity(reader),
                          method="possession/1", **begin, through=deadline))
    exchange(reader, {"BeginRecovery": begin}, {"ChallengeIssued": challenge})
    exchange(reader, {"SubmitEvidence": dict(challenge=digest(compact(challenge)))},
             {"Approved": dict(attempt=attempt, through=deadline)})
    exchange(recipient, {"RetrieveSnapshot": dict(attempt=attempt)},
             {"Snapshot": dict(receipt=receipt, data=data)})
    authority = dict(authority=identity(reader))
    exchange(admin, {"RevokeRecovery": authority}, {"Revoked": authority})
    exchange(recipient, {"RetrieveSnapshot": dict(attempt=attempt)}, "Refused")
    exchange(admin, "TerminateAgreement", {"Terminated": dict(retain_through=1831536000)})
    # Optional review method, in a distinct agreement.
    agreement = [22]*16
    attempt = [23]*16
    pending = dict(attempt=attempt, through=deadline)
    reviewed = sign(service, "recovery/challenge/1",
                    dict(agreement=agreement, attempt=attempt, authority=identity(reader),
                         method="possession-and-review/1", **begin, through=deadline))
    exchange(reader, {"BeginRecovery": begin}, {"ChallengeIssued": reviewed})
    exchange(reader, {"SubmitEvidence": dict(challenge=digest(compact(reviewed)))},
             {"Pending": pending})
    return rows


if __name__ == "__main__":
    print(compact(transcript()).decode())
