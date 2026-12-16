import 'dart:async';

import '../domain/domain_error.dart';

/// Cooperative cancellation. The caller cancels; work checks [throwIfCancelled] between steps, and adapters listen
/// on [whenCancelled] to abort their I/O. Cancelling is not a failure: the operation stops and changes nothing.
final class CancellationToken {
  final Completer<void> _cancelled = Completer<void>();

  bool get isCancelled => _cancelled.isCompleted;

  Future<void> get whenCancelled => _cancelled.future;

  void cancel() {
    if (!isCancelled) _cancelled.complete();
  }

  void throwIfCancelled() {
    if (isCancelled) throw const Cancelled();
  }
}
