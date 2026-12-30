;;; xagit-frame-test.el --- tests for xagit.el's frame filter  -*- lexical-binding: t; -*-

(require 'ert)
(require 'term)
(load (expand-file-name "../xagit.el" (file-name-directory (or load-file-name buffer-file-name))) nil t)

(defvar xagit-test-chunks nil)

(defun xagit-test-stub (_proc str)
  (push str xagit-test-chunks))

(defmacro xagit-test-with-proc (&rest body)
  `(let ((proc (start-process "xagit-test" nil "cat"))
         (xagit-test-chunks nil))
     (unwind-protect
         (progn
           (set-process-filter proc #'xagit--term-filter)
           (cl-letf (((symbol-function 'term-emulate-terminal) #'xagit-test-stub))
             ,@body))
       (when (process-live-p proc) (delete-process proc)))))

(ert-deftest xagit-frame-complete-in-one-call ()
  (xagit-test-with-proc
   (xagit--term-filter proc (concat "\e[?2026h" "row1" "row2" "\e[?2026l"))
   (should (= (length xagit-test-chunks) 1))
   (should (string-match-p "row1.*row2" (car xagit-test-chunks)))
   (should-not (process-get proc 'xagit-pending))))

(ert-deftest xagit-frame-split-across-reads ()
  (xagit-test-with-proc
   (xagit--term-filter proc "\e[?2026hrow1")
   (should (null xagit-test-chunks))
   (xagit--term-filter proc "row2")
   (should (null xagit-test-chunks))
   (xagit--term-filter proc "\e[?2026l")
   (should (= (length xagit-test-chunks) 1))
   (should (string-match-p "row1row2" (car xagit-test-chunks)))))

(ert-deftest xagit-frame-then-ordinary-output ()
  (xagit-test-with-proc
   (xagit--term-filter proc (concat "\e[?2026hA\e[?2026l" "prompt"))
   (should (= (length xagit-test-chunks) 2))
   (should (equal (car xagit-test-chunks) "prompt"))))

(ert-deftest xagit-frame-two-frames-in-one-read ()
  (xagit-test-with-proc
   (xagit--term-filter proc (concat "\e[?2026hA\e[?2026l" "\e[?2026hB\e[?2026l"))
   (should (= (length xagit-test-chunks) 2))
   (should (string-match-p "A" (nth 1 xagit-test-chunks)))
   (should (string-match-p "B" (car xagit-test-chunks)))))

(provide 'xagit-frame-test)
;;; xagit-frame-test.el ends here

(ert-deftest xagit-quit-key-is-bound-as-a-sequence ()
  (let ((m (xagit--raw-map)))
    (should (eq (lookup-key m (kbd "C-x C-c")) 'xagit--send-quit))
    (should (keymapp (lookup-key m (kbd "C-x"))))
    ;; C-c / C-g are still raw, and the escape key is not C-c
    (should (eq (lookup-key m (kbd "C-c")) 'term-send-raw))
    (should (eq (lookup-key m (kbd "C-g")) 'term-send-raw))
    (should-not (eq (lookup-key m (kbd "C-c"))
                    (lookup-key term-raw-map (kbd "C-c"))))))

(ert-deftest xagit-send-quit-sends-both-control-bytes ()
  (xagit-test-with-proc
   (cl-letf (((symbol-function 'term-send-raw-string)
              (lambda (s) (push s xagit-test-chunks))))
     (set-process-filter proc nil)
     (with-temp-buffer
       (let ((proc proc))
         (cl-letf (((symbol-function 'get-buffer-process) (lambda (_) proc)))
           (xagit--send-quit))))
     (should (equal (car xagit-test-chunks) "\C-x\C-c")))))
